use std::ffi::OsStr;
use std::process::{Command, Stdio};

/// CREATE_NO_WINDOW: не показывать консольное окно дочернего процесса.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Собирает команду без всплывающего окна на Windows.
pub fn hidden_command(program: impl AsRef<OsStr>) -> Command {
    hidden_command_with_stdio(program, Stdio::null(), Stdio::null())
}

/// Собирает скрытую команду и сохраняет stdout/stderr для диагностики.
pub fn hidden_command_capture(program: impl AsRef<OsStr>) -> Command {
    hidden_command_with_stdio(program, Stdio::piped(), Stdio::piped())
}

fn hidden_command_with_stdio(program: impl AsRef<OsStr>, stdout: Stdio, stderr: Stdio) -> Command {
    let mut cmd = Command::new(program);
    cmd.stdin(Stdio::null()).stdout(stdout).stderr(stderr);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::{hidden_command, CREATE_NO_WINDOW};

    #[test]
    fn hidden_command_keeps_the_program_name() {
        let cmd = hidden_command("sc");
        assert_eq!(cmd.get_program(), "sc");
        assert_eq!(CREATE_NO_WINDOW, 0x0800_0000);
    }
}
