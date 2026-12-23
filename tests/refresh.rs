//! Exercise incremental commits across independent CLI processes.
mod common;

use common::{compress, Tree};
use manrag::index::{
    status,
    store::{current, Staging},
};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};
use tantivy::{
    collector::Count, query::TermQuery, schema::IndexRecordOption, Index, TantivyDocument, Term,
};

const DEMO: &str = include_str!("fixtures/demo.1");
const SHORT: &str = ".TH DEMO 1\n.SH DESCRIPTION\nA replacement passage.\n";

struct Fixture {
    tree: Tree,
    data: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let tree = Tree::new();
        let data = tree.0.join("data");
        tree.file("manuals/man1/demo.1", DEMO);
        Self { tree, data }
    }

    fn run(&self, command: &str, args: &[&str]) -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_manrag"));
        cmd.arg(command)
            .arg("--data-dir")
            .arg(&self.data)
            .args(args);
        if command == "status" {
            // Status must work even without any manual tools.
            cmd.env("PATH", &self.tree.0);
        } else {
            cmd.env("MANPATH", self.tree.0.join("manuals"));
        }
        cmd.output().unwrap()
    }

    fn refresh(&self) -> manrag::index::IngestStats {
        let output = self.run("index", &[]);
        assert!(output.status.success(), "{output:?}");
        status(&self.data).unwrap().stats
    }

    fn index(&self) -> Index {
        Index::open_in_dir(current(&self.data).unwrap()).unwrap()
    }

    fn count(&self, name: &str, text: &str) -> usize {
        let index = self.index();
        let field = index.schema().get_field(name).unwrap();
        let query = TermQuery::new(Term::from_field_text(field, text), IndexRecordOption::Basic);
        index
            .reader()
            .unwrap()
            .searcher()
            .search(&query, &Count)
            .unwrap()
    }
}

#[test]
fn replaces_all_old_chunks_and_removes_even_the_last_source() {
    let f = Fixture::new();
    assert_eq!(f.refresh().chunks, 4);
    let file = f.tree.file("manuals/man1/demo.1", SHORT);
    let other = f
        .tree
        .file("manuals/man3/demo.3.gz", compress("gzip", DEMO.as_bytes()));
    let next = f.refresh();
    assert_eq!((next.rendered, next.pages, next.chunks), (2, 2, 5));
    assert_eq!(f.count("manual_section", "1"), 1);
    assert_eq!(f.count("options", "-r"), 1);
    assert_eq!(f.count("content", "replacement"), 1);
    fs::remove_file(other).unwrap();
    let next = f.refresh();
    assert_eq!((next.unchanged, next.removed, next.chunks), (1, 1, 1));
    assert_eq!(f.count("options", "-r"), 0);
    fs::remove_file(file).unwrap();
    let empty = f.refresh();
    assert_eq!((empty.removed, empty.pages, empty.chunks), (1, 0, 0));
    assert_eq!(f.refresh().rendered, 0);
    f.tree.file("manuals/man1/demo.1", DEMO);
    assert_eq!(f.refresh().chunks, 4);
}

#[test]
fn alias_retarget_and_removal_refresh_only_affected_pages() {
    let f = Fixture::new();
    f.tree.file("manuals/man1/second.1", SHORT);
    let redirect = f.tree.file("manuals/man1/link.1", ".so man1/demo.1\n");
    f.tree.link("manuals/man1/chain.1", "link.1");
    assert_eq!(f.refresh().chunks, 5);
    assert_eq!(f.count("alias", "chain"), 4);
    assert_eq!(f.refresh().rendered, 0);
    fs::write(&redirect, ".so man1/second.1\n").unwrap();
    assert_eq!(f.refresh().rendered, 2);
    assert_eq!(f.count("alias_with_section", "link(1)"), 1);
    assert_eq!(f.count("alias", "chain"), 1);
    fs::remove_file(redirect).unwrap();
    fs::remove_file(f.tree.0.join("manuals/man1/chain.1")).unwrap();
    assert_eq!(f.refresh().rendered, 1);
    assert_eq!(f.count("alias", "chain"), 0);
    assert_eq!(f.refresh().rendered, 0);
}

#[test]
fn stale_sources_survive_partial_scans_and_failed_renders_until_retry() {
    let f = Fixture::new();
    let other = f.tree.file("manuals/man3/demo.3", SHORT);
    f.refresh();
    let hidden = f.tree.0.join("outside");
    fs::rename(other.parent().unwrap(), &hidden).unwrap();
    f.tree.file("manuals/man1/demo.1", "");
    let partial = f.refresh();
    assert_eq!(
        (
            partial.pages,
            partial.chunks,
            partial.stale,
            partial.skipped
        ),
        (2, 5, 2, 1)
    );
    assert_eq!(f.count("options", "-r"), 1);
    assert_eq!(f.refresh().skipped, 1);
    fs::rename(hidden, other.parent().unwrap()).unwrap();
    f.tree.file("manuals/man1/demo.1", SHORT);
    let recovered = f.refresh();
    assert_eq!(
        (recovered.rendered, recovered.unchanged, recovered.stale),
        (1, 1, 0)
    );
    assert_eq!(f.count("options", "-r"), 0);
    fs::remove_file(&other).unwrap();
    f.tree.link("manuals/man3/demo.3", "broken.3");
    let failed = f.refresh();
    assert_eq!((failed.issues, failed.stale, failed.removed), (1, 1, 0));
    assert_eq!(f.count("manual_section", "3"), 1);
}

#[test]
fn contention_and_interrupted_delete_leave_committed_state_intact() {
    let f = Fixture::new();
    f.refresh();
    let before = status(&f.data).unwrap();
    let lock = Staging::begin(&f.data, true).unwrap();
    f.tree.file("manuals/man1/demo.1", SHORT);
    let blocked = f.run("index", &[]);
    assert!(!blocked.status.success());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("another index build"));
    drop(lock);
    {
        let index = f.index();
        let mut writer = index
            .writer_with_num_threads::<TantivyDocument>(1, 32 * 1024 * 1024)
            .unwrap();
        writer.delete_all_documents().unwrap();
        // Simulate interruption after preparing changes but before publication.
        let mut pending = writer.prepare_commit().unwrap();
        pending.set_payload("uncommitted");
    }
    assert_eq!(status(&f.data).unwrap(), before);
    assert_eq!(f.count("options", "-r"), 1);
    assert_eq!(f.refresh().rendered, 1);
    assert_eq!(f.count("options", "-r"), 0);
}

#[test]
fn status_is_read_only_handles_m15_and_guides_recovery() {
    let f = Fixture::new();
    let missing = f.run("status", &[]);
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("manrag index"));
    assert!(!f.data.exists());
    f.refresh();
    let set_payload = |value| {
        let mut writer = f
            .index()
            .writer_with_num_threads::<TantivyDocument>(1, 32 * 1024 * 1024)
            .unwrap();
        let mut commit = writer.prepare_commit().unwrap();
        commit.set_payload(value);
        commit.commit().unwrap();
        writer.wait_merging_threads().unwrap();
    };
    set_payload("manrag-v1");
    let legacy = status(&f.data).unwrap();
    assert!(legacy.last_refresh.is_none());
    assert_eq!((legacy.stats.pages, legacy.stats.chunks), (1, 4));
    assert_eq!(f.refresh().rendered, 0);
    let report = f.run("status", &[]);
    assert!(report.status.success(), "{report:?}");
    let text = String::from_utf8(report.stdout).unwrap();
    for expected in [
        "Index:",
        "Schema: manrag-v1",
        "Pages: 1",
        "Chunks: 4",
        "UTC",
    ] {
        assert!(text.contains(expected), "{text}");
    }
    set_payload("manrag-v99");
    for cmd in ["status", "index"] {
        let output = f.run(cmd, &[]);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("--rebuild"));
    }
    assert!(f.run("index", &["--rebuild"]).status.success());
    fs::write(current(&f.data).unwrap().join("meta.json"), b"corrupt").unwrap();
    let bad = f.run("status", &[]);
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("--rebuild"));
    assert!(f.run("index", &["--rebuild"]).status.success());
    assert_eq!(f.refresh().unchanged, 1);
}
