use std::{env, ffi::OsStr, path::Path, process::Command};

fn run_godot(executable: &OsStr, args: &[&str]) -> String {
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("project");
    let output = Command::new(executable)
        .current_dir(project)
        .args(args)
        .output()
        .unwrap_or_else(|error| {
            panic!(
                "Could not start {executable:?}: {error}. Set GODOT_BIN to the Godot executable."
            )
        });
    let log = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "Godot {}\n{log}", output.status);
    log
}

#[test]
fn project_starts_and_processes_a_frame() {
    let executable = env::var_os("GODOT_BIN").unwrap_or_else(|| "godot".into());
    let version = include_str!("../../.godot-version").trim();
    let prefix = format!("{version}.stable.");
    let reported = run_godot(&executable, &["--version"]);
    assert!(
        reported
            .lines()
            .any(|line| line.trim().starts_with(&prefix)),
        "Expected Godot {version} stable, got:\n{reported}"
    );

    // An unloaded scene script can leave Godot running until --quit-after exits successfully.
    let log = run_godot(
        &executable,
        &["--headless", "--path", ".", "--quit-after", "120"],
    );
    assert!(
        log.lines().any(|line| line.trim() == "YIO_GODOT_SMOKE_OK"),
        "The scene did not complete a frame:\n{log}"
    );
}
