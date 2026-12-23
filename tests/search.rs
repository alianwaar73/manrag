//! Search the committed fixture index after taking the source manuals offline.
mod common;

use common::{compress, Tree};
use manrag::search::search;
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const DEMO: &str = include_str!("fixtures/demo.1");

fn cli(data: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_manrag"))
        .arg("search")
        .arg("--data-dir")
        .arg(data)
        .args(args)
        .env("PATH", data)
        .output()
        .unwrap()
}

fn build(tree: &Tree) -> PathBuf {
    let data = tree.0.join("data");
    let output = Command::new(env!("CARGO_BIN_EXE_manrag"))
        .arg("index")
        .arg("--data-dir")
        .arg(&data)
        .env(
            "MANPATH",
            std::env::join_paths([tree.0.join("first"), tree.0.join("second")]).unwrap(),
        )
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    fs::remove_dir_all(tree.0.join("first")).unwrap();
    fs::remove_dir_all(tree.0.join("second")).unwrap();
    data
}

fn fixture() -> (Tree, PathBuf) {
    let tree = Tree::new();
    tree.file("first/man1/demo.1.gz", compress("gzip", DEMO.as_bytes()));
    tree.link("first/man1/alt.1", "demo.1.gz");
    tree.file("second/man1/demo.1", DEMO);
    tree.file(
        "second/man3/demo.3",
        ".TH DEMO 3\n.SH NAME\ndemo \\- library routine\n.SH DESCRIPTION\nReturn the result.\n",
    );
    tree.file("second/man1/other.1", ".TH OTHER 1\n.SH OPTIONS\n.TP\n.B \\-r\nOther recursive operation.\n.TP\n.B \\--unique\nA different tool.\n");
    let data = build(&tree);
    (tree, data)
}

#[test]
fn flags_are_literal_scoped_and_case_sensitive() {
    let (_tree, data) = fixture();
    let lower = search(&data, "What does -r do for demo?", 5).unwrap();
    assert_eq!(lower.len(), 1, "identical evidence from two providers");
    assert_eq!(lower[0].heading, "OPTIONS");
    assert!(lower[0].snippet.contains("Visit each directory"));
    let upper = search(&data, "demo -R", 5).unwrap();
    assert!(upper[0].snippet.contains("Keep the case"));
    assert_ne!(lower[0].chunk_id, upper[0].chunk_id);
    let long = search(&data, "demo --really-long-option-name=value", 5).unwrap();
    assert_eq!(long[0].chunk_id, upper[0].chunk_id);
    assert!(search(&data, "demo --unique", 5).unwrap().is_empty());
    assert!(search(&data, "demo --Recursive", 5).unwrap().is_empty());
    assert!(search(&data, "demo(3) -r", 5).unwrap().is_empty());
    assert!(!search(&data, "-r", 5).unwrap().is_empty());
}

#[test]
fn section_references_and_aliases_keep_canonical_citations() {
    let (tree, data) = fixture();
    let hits = search(&data, "How do alt(1) and demo(3) differ?", 2).unwrap();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].page_name, "demo");
    assert_eq!(hits[0].manual_section, "1");
    assert_eq!(hits[0].matched_alias.as_deref(), Some("alt(1)"));
    assert_eq!(hits[0].source_path, tree.0.join("first/man1/demo.1.gz"));
    assert_eq!(hits[1].manual_section, "3");
    assert!(hits[1].snippet.contains("library routine"));
    assert!(hits
        .iter()
        .all(|hit| hit.chunk_id.starts_with("v1-") && hit.score.is_finite()));
    assert!(search(&data, "demo(7)", 5).unwrap().is_empty());
    let output = cli(&data, &["--limit", "1", "alt -r"]);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    for s in [
        "demo(1) via alt(1) > OPTIONS",
        "demo.1.gz",
        "v1-",
        "Visit each directory",
    ] {
        assert!(text.contains(s), "{text}");
    }
    assert!(!text.contains("2. "));
}

#[test]
fn bm25_ranks_prose_and_snippets_keep_unicode_context() {
    let tree = Tree::new();
    let long = format!(
        ".TH SAMPLE 1\n.SH DESCRIPTION\n{} Résumé café snowflake. {}\n",
        "Unicode ".repeat(70),
        "data ".repeat(80)
    );
    tree.file("first/fr/man1/sample.1", long);
    tree.file(
        "second/man1/light.1",
        ".TH LIGHT 1\n.SH NAME\nlight \\- café\n",
    );
    let data = build(&tree);
    let hits = search(&data, "résumé café snowflake", 2).unwrap();
    assert_eq!(hits[0].locale.as_deref(), Some("fr"));
    assert!(
        hits[0].snippet.contains("Résumé café snowflake"),
        "{hits:?}"
    );
    assert!(hits[0].snippet.chars().count() <= 282);
    assert!(hits[0].score > hits[1].score);
    assert_eq!(
        hits[0].chunk_id,
        search(&data, "snowflake", 1).unwrap()[0].chunk_id
    );
}

#[test]
fn errors_are_distinct_from_absent_evidence_and_input_is_inert() {
    let (tree, data) = fixture();
    let missing = tree.0.join("missing");
    let output = cli(&missing, &["demo"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("manrag index"));
    assert!(!missing.exists());
    for q in [" ", "!!!", &"x".repeat(513), "a(1) b(1) c(1) d(1) e(1)"] {
        assert_eq!(
            search(&data, q, 5).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
    }
    assert!(search(&data, "demo", 0).is_err());
    assert!(!cli(&data, &["--limit", "21", "demo"]).status.success());
    let unknown = cli(&data, &["demo --manrag-nonexistent-option"]);
    assert!(unknown.status.success());
    let text = String::from_utf8(unknown.stdout).unwrap();
    assert!(text.contains("No exact indexed option match"));
    assert!(!text.contains("v1-"));
    assert!(search(&data, "unrecognizablezzz", 5).unwrap().is_empty());
    let marker = tree.0.join("must-not-exist");
    let query = format!(
        r#"demo; $(/usr/bin/touch {}) [* TO *] " OR *"#,
        marker.display()
    );
    assert!(cli(&data, &[&query]).status.success());
    assert!(!marker.exists());
}
