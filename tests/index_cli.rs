//! Each build runs the real CLI in a child process. Read the index only after it exits.
mod common;

use common::{compress, Tree};
use manrag::{discovery::discover_in, index::store::current};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::process::Command;
use std::time::Instant;
use tantivy::collector::TopDocs;
use tantivy::query::TermQuery;
use tantivy::schema::{IndexRecordOption, Value};
use tantivy::{Index, TantivyDocument, Term};

const DEMO: &str = include_str!("fixtures/demo.1");

#[test]
fn separate_cli_process_builds_reopenable_index() {
    let tree = Tree::new();
    let source = tree.file(
        "manuals/fr/man1/demo.1.gz",
        compress("gzip", DEMO.as_bytes()),
    );
    tree.link("manuals/fr/man1/alt.1", "demo.1.gz");
    let manuals = tree.0.join("manuals");
    let data = tree.0.join("data");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_manrag"))
            .env("MANPATH", &manuals)
            .arg("index")
            .arg("--data-dir")
            .arg(&data)
            .args(args)
            .output()
            .unwrap()
    };
    let scan = discover_in([&manuals]);
    let page = &scan.pages[0];
    let text = manrag::render::render(page).unwrap();
    let expected = manrag::chunk::chunks(page, &text)
        .find(|c| c.options.iter().any(|s| s == "-r"))
        .unwrap();

    let verify = |fingerprint: &str| {
        let index = Index::open_in_dir(current(&data).unwrap()).unwrap();
        assert_eq!(manrag::index::status(&data).unwrap().schema, "manrag-v1");
        let reader = index.reader().unwrap();
        let searcher = reader.searcher();
        let schema = index.schema();
        let field = |name| schema.get_field(name).unwrap();
        assert_eq!(searcher.num_docs(), 4);
        let find = |name, value| {
            let term = Term::from_field_text(field(name), value);
            let query = TermQuery::new(term, IndexRecordOption::Basic);
            searcher
                .search(&query, &TopDocs::with_limit(10).order_by_score())
                .unwrap()
        };
        let start = Instant::now();
        let hits = find("options", "-r");
        assert_eq!(hits.len(), 1);
        let doc: TantivyDocument = searcher.doc(hits[0].1).unwrap();
        let lookup = start.elapsed();
        assert_ne!(hits[0].1, find("options", "-R")[0].1);
        assert_eq!(find("alias_with_section", "alt(1)").len(), 4);
        assert_eq!(find("content", "directory")[0].1, hits[0].1);
        let stored = |name| doc.get_first(field(name)).unwrap().as_str().unwrap();
        for (name, value) in [
            ("page_name", "demo"),
            ("manual_section", "1"),
            ("locale", "fr"),
            ("heading", "OPTIONS"),
            ("chunk_id", expected.chunk_id.as_str()),
            ("content", expected.content.as_str()),
            ("source_fingerprint", fingerprint),
        ] {
            assert_eq!(stored(name), value);
        }
        assert_eq!(
            doc.get_first(field("source_path")).unwrap().as_bytes(),
            Some(source.as_os_str().as_bytes())
        );
        assert_eq!(
            doc.get_first(field("ordinal")).unwrap().as_u64(),
            Some(expected.ordinal as u64)
        );
        println!(
            "{}({}) > {} | {} | {} | lookup {lookup:?}\n{}",
            stored("page_name"),
            stored("manual_section"),
            stored("heading"),
            source.display(),
            stored("chunk_id"),
            stored("content")
        );
    };
    let first = run(&[]);
    assert!(first.status.success(), "{first:?}");
    verify(&page.source_fingerprint);
    let old = current(&data).unwrap();
    let repeat = run(&[]);
    assert!(repeat.status.success(), "{repeat:?}");
    assert!(String::from_utf8_lossy(&repeat.stdout).contains("Rendered: 0  Unchanged: 1"));
    assert_eq!(current(&data).unwrap(), old);
    verify(&page.source_fingerprint);
    fs::write(&source, []).unwrap();
    assert!(!run(&["--rebuild"]).status.success());
    assert_eq!(current(&data).unwrap(), old);
    verify(&page.source_fingerprint);
    fs::write(&source, compress("gzip", DEMO.as_bytes())).unwrap();
    assert!(run(&["--rebuild"]).status.success());
    assert_ne!(current(&data).unwrap(), old);
    verify(&discover_in([&manuals]).pages[0].source_fingerprint);
}

#[test]
fn default_xdg_index_keeps_sections_and_providers_distinct() {
    let tree = Tree::new();
    let roots = [tree.0.join("first"), tree.0.join("second")];
    let paths = [
        tree.file("first/man1/demo.1", DEMO),
        tree.file("first/man3/demo.3", DEMO),
        tree.file("second/man1/demo.1", DEMO),
    ];
    tree.file("second/man1/empty.1", "");
    let xdg = tree.0.join("xdg");
    let output = Command::new(env!("CARGO_BIN_EXE_manrag"))
        .env("MANPATH", std::env::join_paths(&roots).unwrap())
        .env("XDG_DATA_HOME", &xdg)
        .arg("index")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("3 pages (12 chunks), skipped 1"));
    assert!(String::from_utf8_lossy(&output.stderr).contains("empty.1"));

    let index = Index::open_in_dir(current(&xdg.join("manrag")).unwrap()).unwrap();
    let schema = index.schema();
    let source = schema.get_field("source_path").unwrap();
    let section = schema.get_field("manual_section").unwrap();
    let searcher = index.reader().unwrap().searcher();
    assert_eq!(searcher.num_docs(), 12);
    for (path, expected) in paths.iter().zip(["1", "3", "1"]) {
        let term = Term::from_field_bytes(source, path.as_os_str().as_bytes());
        let query = TermQuery::new(term, IndexRecordOption::Basic);
        let hits = searcher
            .search(&query, &TopDocs::with_limit(12).order_by_score())
            .unwrap();
        assert_eq!(hits.len(), 4);
        for (_, address) in hits {
            let doc: TantivyDocument = searcher.doc(address).unwrap();
            assert_eq!(doc.get_first(section).unwrap().as_str(), Some(expected));
        }
    }
}

#[test]
fn missing_manpath_never_publishes_an_index() {
    let tree = Tree::new();
    let output = Command::new(env!("CARGO_BIN_EXE_manrag"))
        .env("PATH", &tree.0)
        .env_remove("XDG_DATA_HOME")
        .env("HOME", &tree.0)
        .arg("index")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot run manpath"));
    let root = tree.0.join(".local/share/manrag/index");
    assert_eq!(fs::read_dir(root).unwrap().count(), 0);
}
