//! List chunks, or inspect one option with `cargo run --example chunk -- grep 1 -r`.

mod common;

use manrag::{chunk::chunks, discovery::discover, render::render};
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !(2..=3).contains(&args.len()) {
        return Err(io::Error::other(
            "usage: cargo run --example chunk -- NAME SECTION [FLAG]",
        ));
    }
    let scan = discover()?;
    let page = common::find_page(&scan, &args[0], &args[1])?;
    let text = render(page)?;
    let mut stdout = io::stdout().lock();
    let mut found = false;
    for chunk in chunks(page, &text) {
        if args
            .get(2)
            .is_some_and(|flag| !chunk.options.contains(flag))
        {
            continue;
        }
        found = true;
        writeln!(
            stdout,
            "{}({}) > {} | {:?} | {} | {} bytes | {}",
            page.page_name,
            page.manual_section,
            chunk.heading,
            page.source_path,
            chunk.chunk_id,
            chunk.content.len(),
            chunk.options.join(", ")
        )?;
        if args.len() == 3 {
            writeln!(stdout, "{}", chunk.content)?;
        }
    }
    if !found {
        return Err(io::Error::other("no matching chunks"));
    }
    Ok(())
}
