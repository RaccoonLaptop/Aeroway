use crate::hidden_command::hidden_command_capture;
use std::io::Read;
use std::path::Path;
use std::process::{Child, ExitStatus};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const DRY_RUN_TIMEOUT: Duration = Duration::from_secs(10);
const LIVE_PROBE: Duration = Duration::from_millis(650);
static PROBE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct ProbeOutput {
    success: bool,
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

struct RunningProbe {
    child: Child,
    stdout: JoinHandle<String>,
    stderr: JoinHandle<String>,
}

/// Проверяет аргументы стратегии через сам `winws2`.
///
/// Сначала пробует `--dry-run`. Если эта сборка его не знает, коротко
/// запускает процесс, читает вывод и гарантированно завершает только
/// тестовый процесс.
pub fn probe_strategy_args(exe: &Path, args: &[String]) -> Result<(), String> {
    if !exe.exists() {
        return Err("не найден winws2".into());
    }
    // Параллельные core_tests одновременно поднимают несколько winws2.exe.
    // Один проход проверки за раз убирает гонку старта Cygwin и повторного dry-run.
    let _guard = PROBE_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let dry = run_until_exit(exe, args, true, DRY_RUN_TIMEOUT)?;
    if dry_run_unsupported(&dry) {
        let live = run_for(exe, args, LIVE_PROBE)?;
        return interpret(&live);
    }
    match interpret(&dry) {
        Ok(()) => Ok(()),
        Err(err) if retryable_dry_run(&dry) => {
            thread::sleep(Duration::from_millis(250));
            let again = run_until_exit(exe, args, true, DRY_RUN_TIMEOUT)?;
            let _ = err;
            interpret(&again)
        }
        Err(err) => Err(err),
    }
}

fn retryable_dry_run(output: &ProbeOutput) -> bool {
    !output.success
        && first_problem_line(&output.stderr).is_none()
        && first_problem_line(&output.stdout).is_none()
}

fn run_until_exit(exe: &Path, args: &[String], dry_run: bool, timeout: Duration) -> Result<ProbeOutput, String> {
    let mut running = spawn(exe, args, dry_run)?;
    let started = Instant::now();
    loop {
        match running.child.try_wait() {
            Ok(Some(status)) => return Ok(finish(running, status.success(), status.code(), false)),
            Ok(None) if started.elapsed() >= timeout => {
                let _ = stop_child(&mut running.child);
                let _ = finish(running, false, None, true);
                return Err("Ошибка winws2: проверка аргументов не завершилась вовремя".into());
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(err) => {
                let _ = stop_child(&mut running.child);
                let _ = finish(running, false, None, true);
                return Err(format!("Ошибка winws2: {err}"));
            }
        }
    }
}

fn run_for(exe: &Path, args: &[String], duration: Duration) -> Result<ProbeOutput, String> {
    let mut running = spawn(exe, args, false)?;
    let started = Instant::now();
    loop {
        match running.child.try_wait() {
            Ok(Some(status)) => return Ok(finish(running, status.success(), status.code(), false)),
            Ok(None) if started.elapsed() >= duration => {
                // Процесс ещё жив: это штатный короткий запуск. Код после kill()
                // на Windows обычно 1, его нельзя считать ошибкой аргументов.
                let _ = stop_child(&mut running.child);
                return Ok(finish(running, true, None, true));
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(err) => {
                let _ = stop_child(&mut running.child);
                let _ = finish(running, false, None, true);
                return Err(format!("Ошибка winws2: {err}"));
            }
        }
    }
}

fn spawn(exe: &Path, args: &[String], dry_run: bool) -> Result<RunningProbe, String> {
    let mut command = hidden_command_capture(exe);
    if dry_run {
        // `--dry-run` ставим первым: иначе неизвестная опция разбирается
        // до этого флага и winws2 уходит в справку вместо кода 1.
        // `--wf-dup-check=0` нужен потому, что dry-run всё равно берёт
        // глобальный mutex фильтра. Параллельная проверка с тем же
        // `--wf-tcp-out` иначе завершается кодом 1.
        command.arg("--dry-run");
        command.arg("--wf-dup-check=0");
    }
    command.args(args);
    let mut child = command
        .spawn()
        .map_err(|err| format!("не удалось запустить winws2 для проверки: {err}"))?;
    let stdout = read_pipe(child.stdout.take());
    let stderr = read_pipe(child.stderr.take());
    Ok(RunningProbe {
        child,
        stdout,
        stderr,
    })
}

fn read_pipe(pipe: Option<impl Read + Send + 'static>) -> JoinHandle<String> {
    thread::spawn(move || {
        let mut text = String::new();
        if let Some(mut pipe) = pipe {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            text = String::from_utf8_lossy(&bytes).into_owned();
        }
        text
    })
}

fn finish(running: RunningProbe, success: bool, code: Option<i32>, killed: bool) -> ProbeOutput {
    let stdout = running.stdout.join().unwrap_or_default();
    let stderr = running.stderr.join().unwrap_or_default();
    ProbeOutput {
        success: if killed { true } else { success },
        code,
        stdout,
        stderr,
    }
}

fn stop_child(child: &mut Child) -> Option<ExitStatus> {
    let _ = child.kill();
    child.wait().ok()
}

fn dry_run_unsupported(output: &ProbeOutput) -> bool {
    let text = combined(output).to_ascii_lowercase();
    text.contains("dry-run")
        && (text.contains("unknown")
            || text.contains("unrecognized")
            || text.contains("invalid option")
            || text.contains("unknown option"))
}

fn interpret(output: &ProbeOutput) -> Result<(), String> {
    let text = combined(output);
    if windivert_permission_only(&text) {
        return Ok(());
    }
    if let Some(line) = first_problem_line(&output.stderr).or_else(|| first_problem_line(&output.stdout)) {
        return Err(format!("Ошибка winws2: {line}"));
    }
    if !output.success {
        let code = output
            .code
            .map(|value| value.to_string())
            .unwrap_or_else(|| "неизвестен".into());
        let line = last_meaningful_line(&output.stderr)
            .or_else(|| last_meaningful_line(&output.stdout))
            .filter(|line| !is_info_line(line))
            .unwrap_or_else(|| format!("код выхода {code}"));
        return Err(format!("Ошибка winws2: {line}"));
    }
    Ok(())
}

fn combined(output: &ProbeOutput) -> String {
    format!("{}\n{}", output.stderr, output.stdout)
}

fn windivert_permission_only(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let permission = lower.contains("access is denied")
        || lower.contains("windivertopen")
        || lower.contains("administrator")
        || lower.contains("requires elevation")
        || lower.contains("отказано в доступе");
    permission && first_problem_line(text).is_none()
}

fn first_problem_line(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .find(|line| is_error_line(line))
        .map(str::to_string)
}

fn is_error_line(line: &str) -> bool {
    if line.is_empty() || is_info_line(line) {
        return false;
    }
    let lower = line.to_ascii_lowercase();
    lower.contains("not found")
        || lower.contains("not accessible")
        || lower.contains("does not exist")
        || lower.contains("invalid")
        || lower.contains("unknown")
        || lower.contains("unrecognized")
        || lower.contains("unrecognised")
        || lower.contains("missing")
        || lower.contains("syntax")
        || lower.contains("cannot")
        || lower.contains("unable")
        || lower.contains("bad ")
        || lower.contains("duplicate")
        || lower.contains("already running")
        || lower.contains("must specify")
        || lower.contains("expected")
        || lower.contains("failed")
        || (lower.contains("error") && !lower.contains("windivert"))
}

fn is_info_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("user defined desync template")
        || lower.contains("user defined desync profile")
        || lower.contains("lua_compat_ver")
        || lower.contains("command line parameters verified")
        || lower.contains("ip/subnets")
        || (lower.contains("loaded ") && lower.contains(" hosts from "))
        || lower.contains("loading ipset")
        || lower.contains("lists summary")
}

fn last_meaningful_line(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty() && !is_info_line(line))
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::{interpret, ProbeOutput};

    fn output(success: bool, code: i32, stderr: &str) -> ProbeOutput {
        ProbeOutput {
            success,
            code: Some(code),
            stdout: String::new(),
            stderr: stderr.into(),
        }
    }

    #[test]
    fn informational_stderr_with_exit_zero_is_valid() {
        let report = interpret(&output(true, 0, "we have 0 user defined desync template(s)\n"));
        assert!(report.is_ok(), "{report:?}");
    }

    #[test]
    fn error_line_wins_over_informational_stderr() {
        let report = interpret(&output(
            false,
            1,
            "we have 1 user defined desync template(s)\ntemplate 'h' not found\n",
        ));
        assert_eq!(report.unwrap_err(), "Ошибка winws2: template 'h' not found");
    }

    #[test]
    fn ipset_load_info_is_not_reported_as_the_error() {
        let report = interpret(&output(
            false,
            1,
            "Loaded 1 ip/subnets from /lists/ipset-all.txt\n",
        ));
        let err = report.unwrap_err();
        assert_eq!(err, "Ошибка winws2: код выхода 1");
        assert!(!err.contains("ip/subnets"), "{err}");
    }

    #[test]
    fn ipset_load_info_with_exit_zero_is_valid() {
        let report = interpret(&output(
            true,
            0,
            "Loaded 1 ip/subnets from /lists/ipset-all.txt\ncommand line parameters verified\n",
        ));
        assert!(report.is_ok(), "{report:?}");
    }

    #[test]
    fn stdout_error_is_reported_when_stderr_is_empty() {
        let report = interpret(&ProbeOutput {
            success: false,
            code: Some(1),
            stdout: "github version 1 (abc) lua_compat_ver 1\nunrecognized option '--unknown-broken-flag'\n".into(),
            stderr: String::new(),
        });
        assert_eq!(
            report.unwrap_err(),
            "Ошибка winws2: unrecognized option '--unknown-broken-flag'"
        );
    }
}
