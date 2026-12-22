use manrag::{discovery::Discovery, ManPage};
use std::io;

/// Select an unlocalized source, falling back to a resolved alias.
pub fn find_page<'a>(scan: &'a Discovery, name: &str, section: &str) -> io::Result<&'a ManPage> {
    let matches = |page: &ManPage| {
        page.page_name == name && page.manual_section == section && page.locale.is_none()
    };
    let alias = scan.aliases.iter().find(|alias| matches(&alias.page));
    scan.pages
        .iter()
        .find(|page| matches(page))
        .or_else(|| {
            alias.and_then(|a| {
                scan.pages
                    .iter()
                    .find(|page| page.source_path == a.target_path)
            })
        })
        .ok_or_else(|| io::Error::other(format!("no unlocalized source for {name:?}({section:?})")))
}
