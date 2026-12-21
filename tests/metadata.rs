use manrag::{Chunk, ManPage};

fn printf_source(section: &str, path: &str, locale: Option<&str>) -> ManPage {
    ManPage {
        page_name: "printf".into(),
        manual_section: section.into(),
        source_path: path.into(),
        locale: locale.map(str::to_owned),
        source_fingerprint: "fixture-version".into(),
    }
}

#[test]
fn same_name_preserves_section_provider_and_locale() {
    let command = printf_source("1", "/usr/share/man/man1/printf.1.gz", None);
    let function = printf_source("3", "/usr/share/man/man3/printf.3.gz", None);
    let local = printf_source("1", "/usr/local/share/man/man1/printf.1.gz", None);
    let translated = printf_source("1", "/usr/share/man/fr/man1/printf.1.gz", Some("fr"));

    assert_ne!(command.manual_section, function.manual_section);
    assert_ne!(command, local);
    assert_eq!(translated.locale.as_deref(), Some("fr"));
    assert_eq!(command.locale, None);
}

#[test]
fn passages_share_one_source_and_keep_their_own_citations() {
    let page = printf_source("1", "/usr/share/man/man1/printf.1.gz", None);
    let synopsis = Chunk {
        page: &page,
        heading: "SYNOPSIS".into(),
        ordinal: 0,
        content: "printf FORMAT".into(),
        options: vec![],
        chunk_id: "fixture-synopsis".into(),
    };
    let options = Chunk {
        page: &page,
        heading: "OPTIONS".into(),
        ordinal: 1,
        content: "--help  Afficher l’aide".into(),
        options: vec!["--help".into()],
        chunk_id: "fixture-options".into(),
    };

    assert!(std::ptr::eq(synopsis.page, options.page));
    assert_ne!(synopsis.chunk_id, options.chunk_id);
    assert_eq!(options.options, ["--help"]);
}
