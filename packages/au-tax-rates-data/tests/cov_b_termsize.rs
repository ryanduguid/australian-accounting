//! `shutil.get_terminal_size().columns` as `rates` sizes its help: $COLUMNS wins whether or not
//! $LINES is set, against CPython 3.15's answers.
mod cov_b_common;

use au_tax_rates_data::termsize::py_int;
use cov_b_common::{case, same_as_python};

#[test]
fn columns_sets_the_width_with_or_without_lines() {
    same_as_python("columns_with_lines");
    same_as_python("columns_without_lines");
    // 40 columns wraps the help text that 80 columns keeps on one line.
    let help = case("columns_without_lines").stdout;
    assert!(help.contains("show this help message\n              and exit"));
    assert_eq!(help, case("columns_with_lines").stdout);
}

#[test]
fn an_oversized_column_count_saturates_rather_than_wrapping() {
    assert_eq!(py_int("99999999999999999999"), Some(i64::MAX));
    assert_eq!(py_int("-99999999999999999999"), Some(-i64::MAX));
}

/// `rates --help` on a pseudo-terminal `columns` wide, with no `$COLUMNS` or `$LINES`.
#[cfg(unix)]
fn help_on_terminal(columns: u16) -> String {
    use std::io::Read;
    use std::os::fd::FromRawFd;
    let mut size = libc::winsize {
        ws_row: 24,
        ws_col: columns,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let (mut master, mut slave) = (0, 0);
    // SAFETY: openpty fills the 2 descriptors; the name and termios are not wanted.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    let made = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut size,
        )
    };
    assert_eq!(made, 0, "a pseudo-terminal");
    // SAFETY: both descriptors are open and owned here, each wrapped once.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    let (mut master, slave) = unsafe {
        (
            std::fs::File::from_raw_fd(master),
            std::fs::File::from_raw_fd(slave),
        )
    };
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_rates"))
        .arg("--help")
        .env_remove("COLUMNS")
        .env_remove("LINES")
        .env("NO_COLOR", "1")
        .stdout(slave)
        .spawn()
        .expect("run rates");
    // Read as the child writes: macOS drops what is unread once the last slave closes.
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        // The read ends in EIO (or 0) once the child's side closes; what came before it is kept.
        let _ = master.read_to_end(&mut bytes);
        bytes
    });
    assert!(child.wait().expect("rates exits").success());
    let bytes = reader.join().expect("the reader thread");
    String::from_utf8(bytes)
        .expect("UTF-8")
        .replace("\r\n", "\n")
}

/// `rates --help` with stdout a pipe and `$COLUMNS` set.
#[cfg(unix)]
fn help_with_columns(columns: &str) -> String {
    let done = std::process::Command::new(env!("CARGO_BIN_EXE_rates"))
        .arg("--help")
        .env_remove("LINES")
        .env("COLUMNS", columns)
        .env("NO_COLOR", "1")
        .output()
        .expect("run rates");
    String::from_utf8(done.stdout).expect("UTF-8")
}

#[cfg(unix)]
#[test]
fn the_terminal_on_stdout_sets_the_width_unless_it_reports_none() {
    // A 40-column terminal wraps as $COLUMNS=40 does; one that reports 0 columns gets 80.
    assert_eq!(help_on_terminal(40), help_with_columns("40"));
    assert_eq!(help_on_terminal(0), help_with_columns("80"));
    assert_ne!(help_with_columns("40"), help_with_columns("80"));
}
