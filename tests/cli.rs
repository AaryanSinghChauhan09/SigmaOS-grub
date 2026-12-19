// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use std::process::Command;

#[test]
fn cli_help_no_args_and_isolated_grub_lifecycle() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_sigmaos-grub");
    let state = std::env::temp_dir().join(format!(
        "sigmaos-grub-it-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&state).unwrap();

    // Act
    let help = Command::new(bin).arg("--help").output().expect("help");
    let no_args = Command::new(bin).output().expect("no args");
    let add = Command::new(bin)
        .env("XDG_STATE_HOME", &state)
        .args([
            "add",
            "trixie",
            "SigmaOS Trixie",
            "/vmlinuz",
            "/initrd.img",
            "quiet splash",
        ])
        .output()
        .expect("add");
    let export = Command::new(bin)
        .env("XDG_STATE_HOME", &state)
        .arg("export")
        .output()
        .expect("export");
    let missing = Command::new(bin)
        .env("XDG_STATE_HOME", &state)
        .args(["get", "does-not-exist"])
        .output()
        .expect("missing");

    // Assert
    assert!(help.status.success());
    assert_eq!(no_args.status.code(), Some(2));
    assert!(
        add.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&add.stderr)
    );
    let cfg = String::from_utf8_lossy(&export.stdout);
    assert!(cfg.contains("SigmaOS Trixie"), "grub.cfg={cfg}");
    assert!(!missing.status.success(), "missing get must exit nonzero");
    let _ = std::fs::remove_dir_all(&state);
}
