mod common;

use common::{compress, Tree};
use manrag::chunk::{chunks, MAX_CHUNK_BYTES};
use manrag::{discovery::discover_in, render::render, ManPage};

fn page() -> ManPage {
    ManPage {
        page_name: "demo".into(),
        manual_section: "1".into(),
        source_path: "/fixture/man1/demo.1".into(),
        locale: None,
        source_fingerprint: "first".into(),
    }
}

#[test]
fn rendered_alias_target_preserves_headings_case_and_option_descriptions() {
    let tree = Tree::new();
    let path = tree.file(
        "man1/demo.1.gz",
        compress("gzip", include_bytes!("fixtures/demo.1")),
    );
    tree.link("man1/alternate.1", "demo.1.gz");
    let scan = discover_in([&tree.0]);
    assert_eq!(scan.aliases[0].target_path, path);
    let page = &scan.pages[0];
    let text = render(page).unwrap();
    let passages: Vec<_> = chunks(page, &text).collect();
    assert_eq!(
        passages
            .iter()
            .map(|c| c.heading.as_str())
            .collect::<Vec<_>>(),
        ["NAME", "OPTIONS", "OPTIONS", "EXAMPLES"]
    );
    assert_eq!(passages[1].options, ["-r", "--recursive"]);
    assert!(passages[1].content.contains("Visit each directory."));
    assert_eq!(passages[2].options, ["-R", "--really-long-option-name"]);
    assert!(passages[2].content.contains("Keep the case"));
    assert!(passages[3].options.is_empty());
    for (ordinal, passage) in passages.iter().enumerate() {
        assert_eq!(passage.ordinal, ordinal);
        assert!(std::ptr::eq(passage.page, page));
    }
}

#[test]
fn option_syntax_preserves_aliases_and_ignores_references_in_prose() {
    let page = page();
    let text = "OPTIONS\n  -e PATTERNS, --regexp=PATTERNS\n      Match patterns.\n\
                \x20 --color[=WHEN], --colour[=WHEN]\n      See also -e.\n\n\
                \x20     Another paragraph.\n  -?, --help  Print help.\n\n\
                More information about --help.";
    let parts: Vec<_> = chunks(&page, text).collect();
    assert_eq!(parts.len(), 4);
    assert_eq!(parts[0].options, ["-e", "--regexp"]);
    assert_eq!(parts[1].options, ["--color", "--colour"]);
    assert!(parts[1].content.contains("Another paragraph."));
    assert_eq!(parts[2].options, ["-?", "--help"]);
    assert!(parts[3].options.is_empty());
}

#[test]
fn empty_unheaded_and_unusual_sections_keep_meaningful_text() {
    let page = page();
    assert!(chunks(&page, " \n\t\n").next().is_none());
    let parts: Vec<_> = chunks(
        &page,
        "A preface.\nÉTAT DE SORTIE\n  succès\nMixed Case\n  text",
    )
    .collect();
    assert_eq!(parts[0].heading, "UNSECTIONED");
    assert_eq!(parts[0].content, "A preface.");
    assert_eq!(parts[1].heading, "ÉTAT DE SORTIE");
    assert_eq!(parts[1].content, "  succès\nMixed Case\n  text");
    assert_eq!(chunks(&page, "HELLO").next().unwrap().content, "HELLO");
}

#[test]
fn oversized_option_continuations_keep_flags_heading_and_every_character() {
    let page = page();
    let body = format!("  -R, --recursive\n      {}", "🍎界".repeat(2200));
    let text = format!("OPTIONS\n{body}\n  -q\n      Quiet.");
    let parts: Vec<_> = chunks(&page, &text).collect();
    assert!(parts.len() > 3);
    assert_eq!(parts.last().unwrap().options, ["-q"]);
    let long = &parts[..parts.len() - 1];
    for part in long {
        assert!(part.content.len() <= MAX_CHUNK_BYTES);
        assert_eq!(part.heading, "OPTIONS");
        assert_eq!(part.options, ["-R", "--recursive"]);
    }
    assert_eq!(
        long.iter().map(|c| c.content.as_str()).collect::<String>(),
        body
    );
}

#[test]
fn prefers_paragraph_boundaries_then_line_boundaries() {
    let page = page();
    let paragraph = "a".repeat(2500);
    let tail = "b".repeat(2200);
    let text = format!("{paragraph}\n\nshort\n{tail}");
    let parts: Vec<_> = chunks(&page, &text).collect();
    assert_eq!(parts[0].content, paragraph);
    assert_eq!(parts[1].content, format!("short\n{tail}"));
    let text = format!("{paragraph}\n{tail}");
    assert_eq!(chunks(&page, &text).next().unwrap().content, paragraph);
}

#[test]
fn stable_ids_include_source_section_heading_ordinal_and_body() {
    let mut page = page();
    let text = "NAME\n    demo - inspect files";
    let id = |page: &ManPage, text: &str| chunks(page, text).next().unwrap().chunk_id;
    let original = id(&page, text);
    assert_eq!(original, "v1-9eea2b5705c41ef325719cce56b978b2");
    page.source_fingerprint = "different timestamp".into();
    assert_eq!(id(&page, text), original);
    assert_ne!(id(&page, "NAME\n    demo - inspect file"), original);
    assert_ne!(id(&page, "SYNOPSIS\n    demo - inspect files"), original);
    let repeated = format!("{text}\n{text}");
    assert_ne!(chunks(&page, &repeated).nth(1).unwrap().chunk_id, original);
    page.manual_section = "3".into();
    assert_ne!(id(&page, text), original);
    page.manual_section = "1".into();
    page.source_path = "/other/man1/demo.1".into();
    assert_ne!(id(&page, text), original);
}
