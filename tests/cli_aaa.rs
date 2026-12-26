// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_debtags")
}

fn fresh_temp_dir(label: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sigmaos-debtags-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).expect("create temp dir");
    d
}

#[test]
fn help_prints_usage_and_exits_zero_aaa() {
    // Arrange
    let mut cmd = Command::new(bin_path());
    cmd.arg("--help");

    // Act
    let out = cmd.output().expect("spawn debtags");

    // Assert
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("usage: debtags"));
}

#[test]
fn rollup_and_patch_overlay_work_via_cli_aaa() {
    // Arrange
    let d = fresh_temp_dir("rollup");
    let db = d.join("debtags");
    let patch = d.join("vendor.patch");
    fs::write(
        &db,
        "vim: use::editing interface::text-mode\nnano: use::editing\n",
    )
    .unwrap();
    fs::write(
        &patch,
        "nano: +implemented-in::c\nvim: -interface::text-mode, +role::program\n",
    )
    .unwrap();

    let mut cmd = Command::new(bin_path());
    cmd.args([
        format!("--debtags={}", db.display()),
        format!("--patch={}", patch.display()),
        "rollup".into(),
        "use".into(),
    ]);

    // Act
    let out = cmd.output().expect("spawn debtags");

    // Assert
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("use\t2\n"));
    assert!(stdout.contains("use::editing\t2\n"));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn apply_patch_subcommand_outputs_patched_db_aaa() {
    // Arrange
    let d = fresh_temp_dir("apply");
    let db = d.join("debtags");
    let patch = d.join("p.patch");
    fs::write(&db, "foo: a::b\n").unwrap();
    fs::write(&patch, "foo: -a::b, +c::d\n").unwrap();

    let mut cmd = Command::new(bin_path());
    cmd.args([
        format!("--debtags={}", db.display()),
        "apply-patch".into(),
        patch.display().to_string(),
    ]);

    // Act
    let out = cmd.output().expect("spawn debtags");

    // Assert
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "foo: c::d\n");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn missing_debtags_file_exits_nonzero_aaa() {
    // Arrange
    let mut cmd = Command::new(bin_path());
    cmd.args(["--debtags=/nonexistent/debtags", "stats"]);

    // Act
    let out = cmd.output().expect("spawn debtags");

    // Assert
    assert!(!out.status.success());
}

#[test]
fn show_related_check_and_json_work_aaa() {
    // Arrange
    let d = fresh_temp_dir("parity");
    let db = d.join("debtags");
    fs::write(
        &db,
        "vim: use::editing interface::text-mode\nnano: use::editing interface::text-mode\ncurl: protocol::http\n",
    )
    .unwrap();

    // Act
    let show = Command::new(bin_path())
        .args([
            format!("--debtags={}", db.display()),
            "--json".into(),
            "show".into(),
            "vim".into(),
        ])
        .output()
        .unwrap();
    let related = Command::new(bin_path())
        .args([
            format!("--debtags={}", db.display()),
            "--json".into(),
            "related".into(),
            "vim".into(),
        ])
        .output()
        .unwrap();
    let check = Command::new(bin_path())
        .args([
            format!("--debtags={}", db.display()),
            "--json".into(),
            "check".into(),
        ])
        .output()
        .unwrap();
    let ver = Command::new(bin_path()).arg("--version").output().unwrap();
    let _ = fs::remove_dir_all(&d);

    // Assert
    assert!(show.status.success());
    assert!(String::from_utf8_lossy(&show.stdout).contains("\"package\":\"vim\""));
    assert!(related.status.success());
    assert!(String::from_utf8_lossy(&related.stdout).contains("\"package\":\"nano\""));
    assert!(check.status.success());
    assert!(String::from_utf8_lossy(&check.stdout).contains("\"ok\":true"));
    assert!(ver.status.success());
    assert!(String::from_utf8_lossy(&ver.stdout).contains("sigmaos-debtags"));
}
