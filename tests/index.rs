mod common;

use common::{compress, Tree};
use manrag::discovery::discover_in;
use manrag::index::{
    ingest,
    store::{current, Staging},
};
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::fs::{symlink, PermissionsExt};

const DEMO: &str = include_str!("fixtures/demo.1");

#[test]
fn aliases_share_the_provider_and_flags_keep_their_case() {
    let tree = Tree::new();
    let source = tree.file("man1/demo.1.gz", compress("gzip", DEMO.as_bytes()));
    tree.link("man1/alternate.1", "demo.1.gz");
    tree.file("man1/redirect.1", ".so man1/demo.1\n");
    tree.file("man3/demo.3", DEMO);
    tree.file("fr/man1/demo.1", DEMO);
    tree.file("man1/empty.1", "");
    let scan = discover_in([&tree.0]);
    assert!(scan.issues.is_empty(), "{:?}", scan.issues);
    let mut warnings = Vec::new();
    let mut ids = std::collections::HashSet::new();
    let mut flags = Vec::new();
    let stats = ingest(
        &scan,
        |chunk, aliases| {
            assert!(ids.insert(chunk.chunk_id.clone()));
            if chunk.page.source_path == source {
                assert_eq!(aliases.len(), 2);
                assert_eq!(aliases[0].page_name, "alternate");
                assert_eq!(aliases[1].page_name, "redirect");
                if chunk.heading == "OPTIONS" {
                    flags.extend_from_slice(&chunk.options);
                }
            } else {
                assert!(aliases.is_empty());
            }
            Ok(())
        },
        |error| warnings.push(error),
    )
    .unwrap();
    assert_eq!(
        flags,
        ["-r", "--recursive", "-R", "--really-long-option-name"]
    );
    assert_eq!((stats.pages, stats.chunks, stats.skipped), (3, 12, 1));
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].to_string().contains("empty.1"));
}

#[test]
fn failed_writes_and_empty_builds_keep_the_previous_generation() {
    let tree = Tree::new();
    let data = tree.0.join("data");
    let first = Staging::begin(&data, false).unwrap();
    fs::write(first.path().join("fixture"), "previous").unwrap();
    let published = first.publish().unwrap();
    assert!(matches!(Staging::begin(&data, false), Err(e) if e.kind() == ErrorKind::AlreadyExists));

    for empty in [false, true] {
        tree.file("manuals/man1/demo.1", if empty { "" } else { DEMO });
        let scan = discover_in([tree.0.join("manuals")]);
        let build = Staging::begin(&data, true).unwrap();
        let path = build.path().to_path_buf();
        let mut writes = 0;
        let result = ingest(
            &scan,
            |_, _| {
                writes += 1;
                fs::write(path.join("fixture"), "unfinished")?;
                Err(io::Error::from(ErrorKind::StorageFull))
            },
            |_| {},
        );
        if empty {
            assert_eq!(result.unwrap_err().kind(), ErrorKind::InvalidData);
            assert_eq!(writes, 0);
        } else {
            assert_eq!(result.unwrap_err().kind(), ErrorKind::StorageFull);
            assert_eq!(writes, 1);
        }
        drop(build);
        assert!(!path.exists());
        assert_eq!(current(&data).unwrap(), published);
        assert_eq!(fs::read(published.join("fixture")).unwrap(), b"previous");
    }
}

#[test]
fn writer_lock_and_private_generation_switch() {
    let tree = Tree::new();
    let data = tree.0.join("data");
    let first = Staging::begin(&data, false).unwrap();
    for dir in [&data, &data.join("index"), first.path()] {
        assert_eq!(
            fs::metadata(dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }
    assert_eq!(current(&data).unwrap_err().kind(), ErrorKind::NotFound);
    assert!(matches!(Staging::begin(&data, true), Err(e) if e.kind() == ErrorKind::WouldBlock));
    let old = first.publish().unwrap();
    let replacement = Staging::begin(&data, true).unwrap();
    assert_eq!(current(&data).unwrap(), old);
    let new = replacement.publish().unwrap();
    assert_ne!(old, new);
    assert_eq!(current(&data).unwrap(), new);
    assert!(!old.exists());
}

#[test]
fn failed_publication_preserves_old_build() {
    let tree = Tree::new();
    let data = tree.0.join("data");
    let old = Staging::begin(&data, false).unwrap().publish().unwrap();
    let replacement = Staging::begin(&data, true).unwrap();
    let path = replacement.path().to_path_buf();
    fs::write(path.with_extension("next"), "conflict").unwrap();
    assert_eq!(
        replacement.publish().unwrap_err().kind(),
        ErrorKind::AlreadyExists
    );
    assert!(!path.exists());
    assert_eq!(current(&data).unwrap(), old);
}

#[test]
fn rejects_redirected_or_unowned_generations_and_unsafe_storage() {
    let tree = Tree::new();
    let data = tree.0.join("data");
    let root = data.join("index");
    let other = tree.file("other/valuable", "keep");
    tree.link("data/index", "../other");
    fs::set_permissions(&data, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(Staging::begin(&data, true).is_err());
    fs::remove_file(&root).unwrap();
    fs::create_dir(&root).unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(Staging::begin(&data, true).is_err());
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    let pointer = root.join("current");
    symlink("../../other", &pointer).unwrap();
    assert!(Staging::begin(&data, true).is_err());
    fs::remove_file(&pointer).unwrap();
    symlink("gen-42", &pointer).unwrap();
    symlink("../../other", root.join("gen-42")).unwrap();
    assert!(Staging::begin(&data, true).is_err());
    fs::remove_file(root.join("gen-42")).unwrap();
    let unrelated = tree.file("data/index/gen-42/user-file", "keep");
    assert!(Staging::begin(&data, true).is_err());
    assert!(other.exists() && unrelated.exists());

    tree.file("repo/.git/HEAD", "ref: refs/heads/main");
    tree.link("link", "repo");
    assert!(Staging::begin(&tree.0.join("link/local-data"), false).is_err());
    assert!(!tree.0.join("repo/local-data").exists());
    tree.file("worktree/.git", "gitdir: elsewhere");
    assert!(Staging::begin(&tree.0.join("worktree/local-data"), false).is_err());
    let shared = tree.0.join("shared");
    fs::create_dir(&shared).unwrap();
    for mode in [0o775, 0o777] {
        fs::set_permissions(&shared, fs::Permissions::from_mode(mode)).unwrap();
        assert!(Staging::begin(&shared, false).is_err());
        assert!(!shared.join("index").exists());
    }
}
