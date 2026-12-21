use manrag::normalize::normalize;

#[test]
fn cleans_overstrikes_without_changing_unicode_or_flags() {
    let raw =
        "\x08N\x08NA\x08AM\x08ME\x08E\r\n\t_\x08é, 語\x08_ -\x08-r, --recursive  \r\n\n\n  -R";
    assert_eq!(normalize(raw), "NAME\n\té, 語 -r, --recursive\n\n  -R");
}

#[test]
fn removes_colors_links_and_terminal_strings() {
    let raw = "\x1b[1mOPTIONS\x1b[0m\n  \x1b]8;;https://example.test\x1b\\--help\x1b]8;;\x07\n\
               \u{9b}31mλ\u{9b}0m\0\x1bPignored\x1b\\\x1b]unterminated\nNEXT";
    assert_eq!(normalize(raw), "OPTIONS\n  --help\nλ\nNEXT");
}

#[test]
fn removes_repeated_banners_and_keeps_body_references() {
    let raw = "DEMO(1)       Test Manual       DEMO(1)\n\nNAME\n  demo - sample\n\
               See also    DEMO(1)\n\nMore text\n\nTools           2026           DEMO(1)\n\x0c\
               DEMO(1)       Test Manual       DEMO(1)\n\nOPTIONS\n  --demo\n\n\
               Tools           2026           DEMO(1)\n";
    let clean = normalize(raw);
    assert_eq!(
        clean,
        "NAME\n  demo - sample\nSee also    DEMO(1)\n\nMore text\n\nOPTIONS\n  --demo"
    );
    assert_eq!(normalize(&clean), clean);
}

#[test]
fn preserves_first_and_last_lines_without_a_recognized_banner() {
    assert_eq!(
        normalize("\n  leading\n\n  See    test(1)\n"),
        "  leading\n\n  See    test(1)"
    );
    assert_eq!(normalize("\n\x1b[31m\t\x1b[0m\n"), "");
}
