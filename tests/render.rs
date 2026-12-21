mod common;

use common::{compress, Tree};
use manrag::discovery::discover_in;
use manrag::render::{render, MAX_PAGE_BYTES};
use std::io::ErrorKind;

const DEMO: &str = include_str!("fixtures/demo.1");

#[test]
fn plain_and_compressed_pages_render_identically() {
    let tree = Tree::new();
    tree.file("man1/demo.1", DEMO);
    tree.file("man1/packed.1.gz", compress("gzip", DEMO.as_bytes()));
    tree.file("man1/packed.1.xz", compress("xz", DEMO.as_bytes()));
    tree.link("man1/alternate.1", "demo.1");
    let scan = discover_in([&tree.0]);
    assert!(scan.issues.is_empty(), "{:?}", scan.issues);
    assert_eq!(scan.pages.len(), 3);
    assert_eq!(scan.aliases[0].target_path, scan.pages[0].source_path);

    let plain = render(&scan.pages[0]).unwrap();
    assert!(plain.starts_with("NAME\n"), "{plain}");
    assert!(plain.contains("résumé"));
    assert!(plain.contains("\nOPTIONS\n"));
    assert!(plain.contains("    -r, --recursive"));
    assert!(plain.contains("-R, --really-long-option-name"));
    assert!(plain.ends_with("demo --recursive café"), "{plain}");
    assert!(!plain.contains("DEMO(1)"));
    for page in &scan.pages[1..] {
        assert_eq!(render(page).unwrap(), plain);
    }
}

#[test]
fn rejects_empty_binary_unstructured_and_header_only_pages() {
    let tree = Tree::new();
    tree.file("man1/empty.1", "");
    tree.file("man1/binary.1", b".TH BINARY 1\n\0\x01");
    tree.file("man1/malformed.1", "no manual structure\n");
    tree.file("man1/header.1", ".TH HEADER 1\n");
    let scan = discover_in([&tree.0]);
    assert_eq!(scan.pages.len(), 4);
    for page in scan.pages {
        let error = render(&page).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidData, "{error}");
        assert!(error
            .to_string()
            .contains(page.source_path.to_str().unwrap()));
    }
}

#[test]
fn path_is_literal_and_external_roff_requests_are_rejected() {
    let tree = Tree::new();
    let marker = tree.0.join("marker");
    let root = tree.0.join("manuals; echo bait");
    tree.file("manuals; echo bait/man1/demo.1", DEMO);
    let mut page = discover_in([root]).pages.remove(0);
    let unusual = tree.file("man1/--demo; echo ignored.1", DEMO);
    page.source_path = unusual;
    assert!(render(&page).unwrap().contains("--recursive"));

    for request in [
        format!(".sy touch {}", marker.display()),
        ".so /etc/passwd".into(),
        "'so ../other.1".into(),
        ".pso echo unsafe".into(),
    ] {
        tree.file(
            "man1/--demo; echo ignored.1",
            format!("{DEMO}\n{request}\n"),
        );
        let error = render(&page).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidData, "{error}");
        assert!(!marker.exists());
    }
}

#[test]
fn refuses_a_source_replaced_with_a_symlink_after_discovery() {
    let tree = Tree::new();
    let path = tree.file("man1/demo.1", DEMO);
    let scan = discover_in([&tree.0]);
    tree.file("elsewhere.1", DEMO);
    std::fs::remove_file(path).unwrap();
    tree.link("man1/demo.1", "../elsewhere.1");
    assert_eq!(
        render(&scan.pages[0]).unwrap_err().kind(),
        ErrorKind::InvalidData
    );
}

#[test]
fn oversized_source_is_rejected_instead_of_truncated() {
    let tree = Tree::new();
    tree.file(
        "man1/large.1",
        format!("{DEMO}{}", "x\n".repeat(MAX_PAGE_BYTES / 2)),
    );
    let scan = discover_in([&tree.0]);
    let error = render(&scan.pages[0]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidData);
    assert!(error.to_string().contains("limit"));
}
