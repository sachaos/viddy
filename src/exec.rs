use color_eyre::eyre::{OptionExt, Result};
use tokio::process::Command;

pub const HEADER_HEIGHT: u16 = 3;
pub const FOOTER_HEIGHT: u16 = 1;
pub const HISTORY_WIDTH: u16 = 21;

pub fn calculate_command_size(
    terminal_width: u16,
    terminal_height: u16,
    is_no_title: bool,
    timemachine_mode: bool,
    has_vertical_scrollbar: bool,
    has_horizontal_scrollbar: bool,
) -> (u16, u16) {
    let header_height = if is_no_title { 0 } else { HEADER_HEIGHT };
    let history_width = if timemachine_mode { HISTORY_WIDTH } else { 0 };
    let v_scrollbar = if has_vertical_scrollbar { 1 } else { 0 };
    let h_scrollbar = if has_horizontal_scrollbar { 1 } else { 0 };

    let columns = terminal_width
        .saturating_sub(history_width)
        .saturating_sub(v_scrollbar)
        .max(1);
    let lines = terminal_height
        .saturating_sub(header_height)
        .saturating_sub(FOOTER_HEIGHT)
        .saturating_sub(h_scrollbar)
        .max(1);

    (columns, lines)
}

pub fn build_command(
    command: Vec<String>,
    shell: Option<(String, Vec<String>)>,
    size: (u16, u16),
) -> Command {
    let (command, args) = prepare_command(command, shell);
    let mut command = Command::new(command);

    command.env("COLUMNS", size.0.max(1).to_string());
    command.env("LINES", size.1.max(1).to_string());
    command.args(args);
    command
}

pub async fn exec(
    command: Vec<String>,
    shell: Option<(String, Vec<String>)>,
    size: Option<(u16, u16)>,
) -> Result<(Vec<u8>, Vec<u8>, i32)> {
    let size = match size {
        Some((w, h)) => (w.max(1), h.max(1)),
        None => {
            let (w, h) = crossterm::terminal::size()?;
            (w.max(1), h.max(1))
        }
    };
    let mut command = build_command(command, shell, size);
    let result = command.output().await?;

    Ok((
        result.stdout,
        result.stderr,
        result.status.code().ok_or_eyre("failed to get exit code")?,
    ))
}

fn prepare_command(
    command: Vec<String>,
    shell: Option<(String, Vec<String>)>,
) -> (String, Vec<String>) {
    if cfg!(target_os = "windows") && !is_pwsh(&shell) {
        let cmd_str = command.join(" ");
        return ("cmd".to_string(), vec!["/C".to_string(), cmd_str]);
    }

    if let Some((shell, mut shell_options)) = shell {
        shell_options.push("-c".to_string());
        shell_options.push(command.join(" "));
        (shell, shell_options)
    } else {
        (command[0].clone(), command[1..].to_vec())
    }
}

fn is_pwsh(shell: &Option<(String, Vec<String>)>) -> bool {
    if let Some((shell, _)) = shell {
        shell == "pwsh"
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_command_size_default_layout() {
        // 80x24 with title (3) + footer (1), no history, no scrollbars
        assert_eq!(
            calculate_command_size(80, 24, false, false, false, false),
            (80, 20)
        );
    }

    #[test]
    fn test_calculate_command_size_no_title() {
        // 80x24 with no title (0) + footer (1)
        assert_eq!(
            calculate_command_size(80, 24, true, false, false, false),
            (80, 23)
        );
    }

    #[test]
    fn test_calculate_command_size_with_vertical_scrollbar() {
        assert_eq!(
            calculate_command_size(80, 24, false, false, true, false),
            (79, 20)
        );
    }

    #[test]
    fn test_calculate_command_size_with_horizontal_scrollbar() {
        assert_eq!(
            calculate_command_size(80, 24, false, false, false, true),
            (80, 19)
        );
    }

    #[test]
    fn test_calculate_command_size_with_timemachine_and_both_scrollbars() {
        // width: 80 - 21 (history) - 1 (v scrollbar) = 58
        // height: 24 - 3 (header) - 1 (footer) - 1 (h scrollbar) = 19
        assert_eq!(
            calculate_command_size(80, 24, false, true, true, true),
            (58, 19)
        );
    }

    #[test]
    fn test_calculate_command_size_small_terminal_no_underflow() {
        assert_eq!(
            calculate_command_size(0, 0, false, true, true, true),
            (1, 1)
        );
        assert_eq!(
            calculate_command_size(10, 2, false, true, true, true),
            (1, 1)
        );
        assert_eq!(
            calculate_command_size(1, 1, true, false, true, true),
            (1, 1)
        );
    }

    #[test]
    fn test_build_command_sets_lines_and_columns_env() {
        let cmd = build_command(vec!["echo".to_string(), "hi".to_string()], None, (79, 20));
        let envs: Vec<_> = cmd.as_std().get_envs().collect();
        assert!(envs.contains(&(
            std::ffi::OsStr::new("COLUMNS"),
            Some(std::ffi::OsStr::new("79"))
        )));
        assert!(envs.contains(&(
            std::ffi::OsStr::new("LINES"),
            Some(std::ffi::OsStr::new("20"))
        )));
    }

    #[test]
    fn test_build_command_clamps_zero_dimensions_to_one() {
        let cmd = build_command(vec!["echo".to_string()], None, (0, 0));
        let envs: Vec<_> = cmd.as_std().get_envs().collect();
        assert!(envs.contains(&(
            std::ffi::OsStr::new("COLUMNS"),
            Some(std::ffi::OsStr::new("1"))
        )));
        assert!(envs.contains(&(
            std::ffi::OsStr::new("LINES"),
            Some(std::ffi::OsStr::new("1"))
        )));
    }
}
