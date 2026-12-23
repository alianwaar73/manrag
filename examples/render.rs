//! Inspect a local source or alias with `cargo run --example render -- printf 1`.

mod common;

use manrag::{discovery::discover, render::render};
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(name), Some(section), None) = (args.next(), args.next(), args.next()) else {
        return Err(io::Error::other(
            "usage: cargo run --example render -- NAME SECTION",
        ));
    };
    let scan = discover()?;
    let page = common::find_page(&scan, &name, &section)?;
    let text = render(page)?;
    eprintln!(
        "{}({}) from {:?}",
        page.page_name, page.manual_section, page.source_path
    );
    writeln!(io::stdout().lock(), "{text}")
}
