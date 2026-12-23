//! Read-only discovery check: `cargo run --example discover -- printf`.

use manrag::discovery::discover;
use std::io;

fn main() -> io::Result<()> {
    let scan = discover()?;
    println!(
        "{} sources, {} aliases, {} issues",
        scan.pages.len(),
        scan.aliases.len(),
        scan.issues.len()
    );
    if let Some(name) = std::env::args().nth(1) {
        for page in scan.pages.iter().filter(|p| p.page_name == name) {
            println!("{}({}) {:?}", name, page.manual_section, page.source_path);
        }
        for alias in scan.aliases.iter().filter(|a| a.page.page_name == name) {
            println!(
                "{}({}) {:?} -> {:?}",
                name, alias.page.manual_section, alias.page.source_path, alias.target_path
            );
        }
    }
    for issue in scan.issues {
        eprintln!("{:?}: {}", issue.path, issue.error);
    }
    Ok(())
}
