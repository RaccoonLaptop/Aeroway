use crate::hidden_command::hidden_command_capture;
use std::io::Read;
use std::path::Path;
use std::process::{Child, ExitStatus};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const DRY_RUN_TIMEOUT: Duration = Duration::from_secs(5);
const LIVE_PROBE: Duration = Duration::from_millis(650);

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
    let dry = run_until_exit(exe, args, true, DRY_RUN_TIMEOUT)?;
    if dry_run_unsupported(&dry) {
        let live = run_for(exe, args, LIVE_PROBE)?;
        return interpret(&live);
    }
    interpret(&dry)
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
    command.args(args);
    if dry_run {
        command.arg("--dry-run");
    }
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
    if let Some(line) = first_problem_line(&text) {
        return Err(format!("Ошибка winws2: {line}"));
    }
    if !output.success {
        let code = output
            .code
            .map(|value| value.to_string())
            .unwrap_or_else(|| "неизвестен".into());
        let line = last_meaningful_line(&text).unwrap_or_else(|| format!("код выхода {code}"));
        return Err(format!("Ошибка winws2: {line}"));
    }
    Ok(())
}

fn combined(output: &ProbeOutput) -> String {
    format!("{}\n{}", output.stdout, output.stderr)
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
        || lower.contains("invalid")
        || lower.contains("unknown")
        || lower.contains("unrecognized")
        || lower.contains("missing")
        || lower.contains("syntax")
        || lower.contains("cannot")
        || lower.contains("unable")
        || lower.contains("bad ")
        || lower.contains("duplicate")
        || lower.contains("expected")
        || lower.contains("failed")
        || (lower.contains("error") && !lower.contains("windivert"))
}

fn is_info_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("user defined desync template")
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
}
