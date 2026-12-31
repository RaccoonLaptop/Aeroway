use crate::hidden_command::hidden_command_capture;
use std::io::Read;
use std::path::Path;
use std::process::Child;
use std::thread;
use std::time::{Duration, Instant};

const DRY_RUN_TIMEOUT: Duration = Duration::from_secs(5);
const LIVE_PROBE: Duration = Duration::from_millis(650);

struct ProbeOutput {
    success: bool,
    stdout: String,
    stderr: String,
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
    let mut child = spawn(exe, args, dry_run)?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(collect(child, status.success())),
            Ok(None) if started.elapsed() >= timeout => {
                stop_child(&mut child);
                return Err("Ошибка winws2: проверка аргументов не завершилась вовремя".into());
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(err) => {
                stop_child(&mut child);
                return Err(format!("Ошибка winws2: {err}"));
            }
        }
    }
}

fn run_for(exe: &Path, args: &[String], duration: Duration) -> Result<ProbeOutput, String> {
    let mut child = spawn(exe, args, false)?;
    thread::sleep(duration);
    let success = match child.try_wait() {
        Ok(Some(status)) => status.success(),
        Ok(None) => {
            stop_child(&mut child);
            true
        }
        Err(err) => {
            stop_child(&mut child);
            return Err(format!("Ошибка winws2: {err}"));
        }
    };
    Ok(collect(child, success))
}

fn spawn(exe: &Path, args: &[String], dry_run: bool) -> Result<Child, String> {
    let mut command = hidden_command_capture(exe);
    command.args(args);
    if dry_run {
        command.arg("--dry-run");
    }
    command
        .spawn()
        .map_err(|err| format!("не удалось запустить winws2 для проверки: {err}"))
}

fn collect(mut child: Child, success: bool) -> ProbeOutput {
    let mut stdout = String::new();
    let mut stderr = String::new();
    if let Some(mut pipe) = child.stdout.take() {
        let _ = pipe.read_to_string(&mut stdout);
    }
    if let Some(mut pipe) = child.stderr.take() {
        let _ = pipe.read_to_string(&mut stderr);
    }
    let _ = child.wait();
    ProbeOutput {
        success,
        stdout,
        stderr,
    }
}

fn stop_child(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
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
        let line = first_nonempty(&text).unwrap_or_else(|| "ненулевой код выхода".into());
        return Err(format!("Ошибка winws2: {line}"));
    }
    if !output.stderr.trim().is_empty() {
        let line = first_nonempty(&output.stderr).unwrap_or_else(|| output.stderr.trim().to_string());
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
    text.lines().map(str::trim).find(|line| {
        if line.is_empty() {
            return false;
        }
        let lower = line.to_ascii_lowercase();
        lower.contains("template")
            || lower.contains("unknown option")
            || lower.contains("unrecognized")
            || lower.contains("invalid")
            || lower.contains("missing")
            || lower.contains("not found")
            || lower.contains("failed")
            || (lower.contains("error") && !lower.contains("windivert"))
    }).map(str::to_string)
}

fn first_nonempty(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_string)
}
