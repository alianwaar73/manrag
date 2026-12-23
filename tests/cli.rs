//! Exercise the real executable with predictable replacements for man-db.

use std::process::{Command, Output};

fn manrag() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_manrag"));
    command.env(
        "PATH",
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/bin"),
    );
    command
}

fn success(args: &[&str]) -> String {
    let output = manrag().args(args).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn failure(output: Output) -> String {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(error.starts_with("manrag: "), "{error}");
    error
}

#[test]
fn doctor_reports_versions_and_manual_roots() {
    let report = success(&["doctor"]);
    for tool in ["man", "apropos", "manpath"] {
        assert!(report.contains(&format!("[ok] {tool}: {tool} fixture")));
    }
    assert!(report.contains("MANPATH: /fixture/man:/fixture/local/man"));
}

#[test]
fn doctor_reports_missing_man() {
    let output = manrag()
        .env(
            "PATH",
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures"),
        )
        .arg("doctor")
        .output()
        .unwrap();
    assert!(failure(output).contains("[missing] man:"));
}

#[test]
fn page_forwards_formatter_settings_and_optional_section() {
    assert_eq!(
        success(&["page", "ls"]),
        "width=88 sgr=1\n[-P]\n[cat]\n[--]\n[ls]\n"
    );
    for flag in ["-s", "--section"] {
        assert_eq!(
            success(&["page", flag, "3p", "printf"]),
            "width=88 sgr=1\n[-P]\n[cat]\n[--]\n[3p]\n[printf]\n"
        );
    }
}

#[test]
fn page_rejects_unsafe_names_and_sections() {
    let name = manrag().args(["page", "ls; id"]).output().unwrap();
    assert!(failure(name).contains("page name must be"));
    let section = manrag()
        .args(["page", "-s", "../3", "printf"])
        .output()
        .unwrap();
    assert!(failure(section).contains("section must be"));
}

#[test]
fn find_passes_the_whole_pattern_as_one_literal_argument() {
    let pattern = "--recursive; echo é";
    assert_eq!(
        success(&["find", "--", pattern]),
        "[--]\n[--recursive; echo é]\n"
    );
}

#[test]
fn find_reports_empty_input_and_apropos_errors() {
    let empty = manrag().args(["find", "  "]).output().unwrap();
    assert!(failure(empty).contains("search pattern must not be empty"));
    let missing = manrag().args(["find", "missing-entry"]).output().unwrap();
    let error = failure(missing);
    assert!(error.contains("apropos failed"));
    assert!(error.contains("nothing appropriate"));
}
