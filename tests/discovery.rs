use manrag::discovery::discover_in;
use std::fs;
use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Tree(PathBuf);

impl Tree {
    fn new() -> Self {
        static ID: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "manrag-discovery-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path.canonicalize().unwrap())
    }

    fn file(&self, name: &str, body: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, body).unwrap();
        path
    }

    fn link(&self, name: &str, target: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        symlink(target, path).unwrap();
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn compress(program: &str, source: &[u8]) -> Vec<u8> {
    let mut child = Command::new(program)
        .arg("-c")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(source).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    output.stdout
}

#[test]
fn discovery_preserves_providers_sections_and_locales_in_stable_order() {
    let tree = Tree::new();
    let system = tree.0.join("system");
    let local = tree.0.join("local");
    tree.file("system/man1/printf.1", ".TH PRINTF 1");
    tree.file("system/man3/printf.3", ".TH PRINTF 3");
    tree.file("system/man3/printf.3p", ".TH PRINTF 3P");
    tree.file("system/man5/systemd.exec.5", ".TH SYSTEMD.EXEC 5");
    tree.file("system/fr_FR.UTF-8/man1/été.1", ".TH ÉTÉ 1");
    tree.file("local/man1/printf.1", ".TH PRINTF 1");
    tree.link("also-system", "system");
    let scan = discover_in([
        &system,
        &local,
        &tree.0.join("also-system"),
        &system.join("fr_FR.UTF-8"),
    ]);
    assert!(scan.issues.is_empty(), "{:?}", scan.issues);
    assert_eq!(scan.pages, discover_in([&local, &system]).pages);
    let identities: Vec<_> = scan
        .pages
        .iter()
        .map(|p| {
            (
                p.page_name.as_str(),
                p.manual_section.as_str(),
                p.locale.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        identities,
        [
            ("printf", "1", None),
            ("été", "1", Some("fr_FR.UTF-8")),
            ("printf", "1", None),
            ("printf", "3", None),
            ("printf", "3p", None),
            ("systemd.exec", "5", None),
        ]
    );
    assert_ne!(scan.pages[0].source_path, scan.pages[2].source_path);
}

#[test]
fn localized_redirects_use_the_translated_source() {
    let tree = Tree::new();
    tree.file("man1/real.1", ".TH REAL 1");
    let translated = tree.file("pt_BR/man1/real.1", ".TH REAL 1");
    tree.file("pt_BR/man1/alias.1", ".so man1/real.1");
    let scan = discover_in([&tree.0]);
    assert!(scan.issues.is_empty());
    assert_eq!(scan.pages.len(), 2);
    assert_eq!(scan.aliases.len(), 1);
    assert_eq!(scan.aliases[0].page.locale.as_deref(), Some("pt_BR"));
    assert_eq!(scan.aliases[0].target_path, translated);
}

#[test]
fn compressed_and_mixed_alias_chains_resolve_to_one_source() {
    let tree = Tree::new();
    let source = tree.file("man3/real.3p.xz", compress("xz", b".TH REAL 3P\n"));
    tree.file("man1/short.1.gz", compress("gzip", b".so man3/real.3p\n"));
    tree.link("man1/link.1", "short.1.gz");
    tree.file("man1/forward.1", ".\\\" redirect\n.so link.1\n");
    let scan = discover_in([&tree.0]);
    assert!(scan.issues.is_empty(), "{:?}", scan.issues);
    assert_eq!(scan.pages.len(), 1);
    assert_eq!(scan.pages[0].source_path, source);
    assert_eq!(scan.pages[0].manual_section, "3p");
    let names: Vec<_> = scan
        .aliases
        .iter()
        .map(|a| a.page.page_name.as_str())
        .collect();
    assert_eq!(names, ["forward", "link", "short"]);
    assert!(scan.aliases.iter().all(|a| a.target_path == source));
    assert_eq!(scan.aliases, discover_in([&tree.0]).aliases);
}

#[test]
fn invalid_aliases_are_reported_without_leaving_the_root() {
    let tree = Tree::new();
    tree.file("outside/man1/external.1", ".TH EXTERNAL 1");
    tree.link("root/man1/escape.1", "../../outside/man1/external.1");
    tree.link("root/man1/missing.1", "gone.1");
    tree.link("root/man1/loop.1", "loop.1");
    tree.link("root/fr", "../outside");
    tree.file("root/man1/a.1", ".so b.1");
    tree.file("root/man1/b.1", ".so a.1");
    tree.file("root/man1/bad.1", ".so ../../outside/man1/external.1");
    tree.file("root/man1/abs.1", ".so /etc/passwd");
    tree.file("root/man1/lost.1", ".so man1/no-such-page.1");
    let ok = tree.file("root/man1/ok.1", ".TH OK 1");
    let scan = discover_in([tree.0.join("root")]);
    assert_eq!(scan.pages.len(), 1);
    assert_eq!(scan.pages[0].source_path, ok);
    assert!(scan.aliases.is_empty());
    let issues: Vec<_> = scan
        .issues
        .iter()
        .map(|i| i.path.file_name().unwrap().to_str().unwrap())
        .collect();
    assert_eq!(
        issues,
        [
            "a.1",
            "abs.1",
            "b.1",
            "bad.1",
            "escape.1",
            "loop.1",
            "lost.1",
            "missing.1"
        ]
    );
}

#[test]
fn skips_cache_files_invalid_names_and_unrelated_directories() {
    let tree = Tree::new();
    for name in [
        "cat1/stale.1",
        "man1/mismatch.3",
        "man1/.1",
        "man1/--help.1",
        "man1/ls;id.1",
        "man1/foo.1.bak",
        "man1/page.1~",
        "man1/subdir/page.1",
        "unrelated/man1/other.1",
    ] {
        tree.file(name, "ignored");
    }
    let scan = discover_in([&tree.0]);
    assert!(scan.pages.is_empty());
    assert!(scan.aliases.is_empty());
    assert!(scan.issues.is_empty());
}

#[test]
fn incomplete_scan_is_distinguishable_from_an_empty_tree() {
    let tree = Tree::new();
    let empty = discover_in([&tree.0]);
    assert!(empty.pages.is_empty() && empty.issues.is_empty());
    let missing = tree.0.join("missing");
    let bad = tree.file("man1/corrupt.1.gz", "broken gzip");
    let ok = tree.file("man1/good.1", ".TH GOOD 1");
    let scan = discover_in([&missing, &tree.0]);
    assert_eq!(scan.pages[0].source_path, ok);
    assert_eq!(scan.issues.len(), 2);
    assert_eq!(scan.issues[0].path, bad);
    assert_eq!(scan.issues[1].path, missing);
    assert_eq!(scan.issues[1].error.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn embedded_includes_are_not_standalone_redirects() {
    let tree = Tree::new();
    tree.file("man1/include.1", ".so other.1\n.SH OPTIONS\n");
    tree.file("man1/empty.1", "");
    tree.file("man1/expanded.1.gz", compress("gzip", &[b'a'; 65536]));
    let scan = discover_in([&tree.0]);
    assert_eq!(scan.pages.len(), 3);
    assert!(scan.aliases.is_empty());
    assert!(scan.issues.is_empty());
    let before = &scan.pages[1].source_fingerprint;
    tree.file("man1/expanded.1.gz", compress("gzip", b".TH CHANGED 1"));
    assert_ne!(before, &discover_in([&tree.0]).pages[1].source_fingerprint);
}
