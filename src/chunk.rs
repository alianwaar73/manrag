//! Turn normalized text into bounded, individually citable passages.

use crate::{Chunk, ManPage};
use std::os::unix::ffi::OsStrExt;

/// Maximum size of each passage's UTF-8 content. Metadata is separate.
pub const MAX_CHUNK_BYTES: usize = 4096;
const TARGET_BYTES: usize = MAX_CHUNK_BYTES / 2;

/// Yield passages in reading order, starting the ordinal at zero for each page.
///
/// Pass a discovered source and its [rendered text](crate::render::render).
/// Unindented uppercase headings apply to subsequent passages. Text before
/// the first recognized heading uses `UNSECTIONED`. Each option definition
/// starts a new block, and its exact flags also label any continuation chunks.
///
/// ```
/// use manrag::{chunk::chunks, ManPage};
///
/// let page = ManPage {
///     page_name: "demo".into(),
///     manual_section: "1".into(),
///     source_path: "/example/man1/demo.1".into(),
///     locale: None,
///     source_fingerprint: "fixture".into(),
/// };
/// let text = "OPTIONS\n    -r, --recursive\n        Visit subdirectories.";
/// let first = chunks(&page, text).next().unwrap();
/// assert_eq!(first.heading, "OPTIONS");
/// assert_eq!(first.options, ["-r", "--recursive"]);
/// assert!(first.content.contains("Visit subdirectories."));
/// ```
pub fn chunks<'page, 'text>(
    page: &'page ManPage,
    text: &'text str,
) -> impl Iterator<Item = Chunk<'page>> + use<'page, 'text> {
    blocks(text)
        .flat_map(|block| {
            split_passages(block.body)
                .map(move |content| (block.heading, content, block.options.clone()))
        })
        .enumerate()
        .map(move |(ordinal, (heading, content, options))| Chunk {
            page,
            heading: heading.into(),
            ordinal,
            content: content.into(),
            options,
            chunk_id: chunk_id(page, heading, ordinal, content),
        })
}

struct Block<'a> {
    heading: &'a str,
    body: &'a str,
    options: Vec<String>,
}

fn blocks(mut rest: &str) -> impl Iterator<Item = Block<'_>> {
    let mut heading = "UNSECTIONED";
    std::iter::from_fn(move || loop {
        let mut lines = rest.split_inclusive('\n');
        let first = lines.next()?;
        if first.trim().is_empty() {
            rest = &rest[first.len()..];
            continue;
        }
        if is_heading(first) && rest.len() > first.len() {
            heading = first.trim_end();
            rest = &rest[first.len()..];
            continue;
        }

        let options = option_names(first);
        let indent = indentation(first);
        let mut end = first.len();
        let mut blank = false;
        for line in lines {
            let starts_option =
                (options.is_empty() || indentation(line) <= indent) && option_label(line).is_some();
            let leaves_option = !options.is_empty()
                && blank
                && !line.trim().is_empty()
                && indentation(line) <= indent;
            if (is_heading(line) && end + line.len() < rest.len()) || starts_option || leaves_option
            {
                break;
            }
            end += line.len();
            blank = line.trim().is_empty();
        }
        let (body, tail) = rest.split_at(end);
        rest = tail;
        return Some(Block {
            heading,
            body: body.trim_end(),
            options,
        });
    })
}

fn is_heading(line: &str) -> bool {
    line.len() <= 128
        && !line.starts_with(char::is_whitespace)
        && !line.starts_with('-')
        && line.chars().any(char::is_uppercase)
        && !line.chars().any(char::is_lowercase)
}

fn indentation(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn option_label(line: &str) -> Option<&str> {
    // man-db normally places option labels at column 8. Deeper lines often
    // begin with a reference to another flag inside the description.
    let label = line.trim_start();
    if line.len() - label.len() > 8 || !label.starts_with('-') {
        return None;
    }
    let first = label.split([',', '|', ' ', '\t', '\n']).next()?;
    flag_name(first)?;
    Some(label)
}

fn flag_name(word: &str) -> Option<&str> {
    let flag = word.split(['=', '[']).next()?;
    let name = flag.strip_prefix("--").or_else(|| flag.strip_prefix('-'))?;
    if name.is_empty()
        || name.starts_with('-')
        || flag.len() > MAX_CHUNK_BYTES
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.?#".contains(c))
    {
        return None;
    }
    Some(flag)
}

fn option_names(line: &str) -> Vec<String> {
    let mut names = Vec::new();
    let Some(label) = option_label(line) else {
        return names;
    };
    // Cap alias metadata too, even for a pathological comma-separated line.
    let mut offset = 0;
    for part in label.split([',', '|']) {
        if offset >= MAX_CHUNK_BYTES {
            break;
        }
        offset += part.len() + 1;
        let mut words = part.split_whitespace();
        let Some(flag) = words.next().and_then(flag_name) else {
            break;
        };
        names.push(flag.to_owned());
        // Permit one argument before the next spelling, as in
        // "-e PATTERNS, --regexp=PATTERNS".
        if let Some(alias) = words.next().and_then(flag_name) {
            names.push(alias.to_owned());
        }
        if words.next().is_some() {
            break;
        }
    }
    names
}

fn split_passages(mut rest: &str) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        if rest.len() <= MAX_CHUNK_BYTES {
            return Some(std::mem::take(&mut rest));
        }
        let window = &rest[..rest.floor_char_boundary(MAX_CHUNK_BYTES)];
        let end = window
            .rfind("\n\n")
            .filter(|&i| i >= TARGET_BYTES)
            .or_else(|| window.rfind('\n').filter(|&i| i >= TARGET_BYTES))
            .or_else(|| {
                window
                    .rfind(char::is_whitespace)
                    .filter(|&i| i >= TARGET_BYTES)
            })
            .unwrap_or(window.len());
        let (passage, tail) = rest.split_at(end);
        rest = tail.trim_start_matches('\n');
        Some(passage)
    })
}

// ADR 0002 specifies the byte encoding. Rust's DefaultHasher does not
// promise the same output across toolchain releases.
fn chunk_id(page: &ManPage, heading: &str, ordinal: usize, content: &str) -> String {
    let mut hash = 0x6c62272e07bb014262b821756295c58d_u128;
    for field in [
        page.source_path.as_os_str().as_bytes(),
        page.manual_section.as_bytes(),
        heading.as_bytes(),
        &(ordinal as u64).to_le_bytes(),
        content.as_bytes(),
    ] {
        for byte in (field.len() as u64).to_le_bytes().iter().chain(field) {
            hash ^= u128::from(*byte);
            hash = hash.wrapping_mul(0x0000000001000000000000000000013b);
        }
    }
    format!("v1-{hash:032x}")
}
