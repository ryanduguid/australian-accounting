//! The `lodgeit-adapter` binary passes its arguments to `cli::main` and exits
//! with its code: 0 for help, 2 for a usage error, as argparse exits.
use std::process::Command;

fn adapter(args: &[&str]) -> std::process::Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_lodgeit-adapter"));
    cmd.args(args);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("LODGEIT_ADAPTER_") {
            cmd.env_remove(name);
        }
    }
    cmd.output().expect("run the adapter")
}

#[test]
fn help_exits_zero_with_the_usage_on_stdout() {
    let out = adapter(&["--help"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("usage: "));
}

#[test]
fn a_missing_command_is_a_usage_error() {
    // argparse reports the missing subcommand before the unknown option.
    let out = adapter(&["--no-such-option"]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    // Python's text-mode stderr writes each newline as `\r\n` on Windows.
    let newline = if cfg!(windows) { "\r\n" } else { "\n" };
    assert!(stderr.starts_with("usage: lodgeit-adapter "), "{stderr}");
    assert!(
        stderr.ends_with(&format!(
            "lodgeit-adapter: error: the following arguments are required: command{newline}"
        )),
        "{stderr}"
    );
}

#[test]
fn the_process_environment_leaves_the_network_off_until_asked() {
    // The child runs without the enable variable, so nothing can be sent.
    let out = adapter(&["discover"]);
    assert_eq!(out.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("\"status\": \"REFUSED_TO_SEND\""),
        "{stdout}"
    );
    assert!(stdout.contains("Remote access is not enabled"), "{stdout}");
}
