//! Inspect a local source or alias with `cargo run --example render -- printf 1`.

use manrag::{discovery::discover, render::render, ManPage};
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(name), Some(section), None) = (args.next(), args.next(), args.next()) else {
        return Err(io::Error::other(
            "usage: cargo run --example render -- NAME SECTION",
        ));
    };
    let scan = discover()?;
    let matches = |page: &ManPage| {
        page.page_name == name && page.manual_section == section && page.locale.is_none()
    };
    let alias = scan.aliases.iter().find(|alias| matches(&alias.page));
    let page = scan
        .pages
        .iter()
        .find(|page| matches(page))
        .or_else(|| {
            alias.and_then(|a| {
                scan.pages
                    .iter()
                    .find(|page| page.source_path == a.target_path)
            })
        })
        .ok_or_else(|| {
            io::Error::other(format!("no unlocalized source for {name:?}({section:?})"))
        })?;
    let text = render(page)?;
    eprintln!(
        "{}({}) from {:?}",
        page.page_name, page.manual_section, page.source_path
    );
    writeln!(io::stdout().lock(), "{text}")
}
