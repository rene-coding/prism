use std::process::Command;

#[test]
fn help_shows_expected_sections() {
    let output = Command::new(env!("CARGO_BIN_EXE_prism"))
        .arg("--help")
        .output()
        .expect("failed to run prism --help");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("A terminal UI system monitor"));
    assert!(stdout.contains("--refresh-ms"));
    assert!(stdout.contains("--sort"));
    assert!(stdout.contains("--focus"));
}

#[test]
fn version_prints_the_crate_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_prism"))
        .arg("--version")
        .output()
        .expect("failed to run prism --version");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(env!("CARGO_PKG_VERSION")));
}
