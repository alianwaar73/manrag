//! Pure text cleanup for terminal-formatted manual pages.

use std::iter::Peekable;
use std::str::Chars;

/// Remove terminal controls, overstrikes and matching manual-page banners.
///
/// Keeps leading indentation, tabs, paragraph boundaries, Unicode and option
/// spellings. A banner must repeat a title such as `GREP(1)` at both ends
/// of the first nonempty line. Without that evidence the margins are kept.
///
/// ```
/// use manrag::normalize::normalize;
///
/// let text = "OPTIONS\n    \x1b[1m-\x08-r\x1b[0m, --recursive  \n\n    café\n";
/// assert_eq!(normalize(text), "OPTIONS\n    -r, --recursive\n\n    café");
/// ```
pub fn normalize(text: &str) -> String {
    let plain = strip_controls(text);
    let mut lines = plain.lines().map(str::trim_end);
    let header = lines.clone().find(|line| !line.is_empty()).and_then(banner);
    let mut body = String::new();
    let mut blank = false;
    while let Some(line) = lines.next() {
        if line.is_empty() {
            blank = true;
            continue;
        }
        if let Some(title) = header {
            if banner(line) == Some(title) {
                continue;
            }
            // Only remove a matching, right-aligned footer at a page boundary.
            if line
                .strip_suffix(title)
                .is_some_and(|prefix| prefix.ends_with("   "))
                && lines
                    .clone()
                    .find(|next| !next.is_empty())
                    .is_none_or(|next| banner(next) == Some(title))
            {
                continue;
            }
        }
        if !body.is_empty() {
            body.push('\n');
            if blank {
                body.push('\n');
            }
        }
        body.push_str(line);
        blank = false;
    }
    body
}

fn banner(line: &str) -> Option<&str> {
    let mut words = line.split_whitespace();
    let title = words.next()?;
    let (name, section) = title.strip_suffix(')')?.rsplit_once('(')?;
    if name.is_empty() || section.is_empty() || words.next_back()? != title {
        return None;
    }
    Some(title)
}

fn strip_controls(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => {
                if let Some(code) = chars.next_if(|c| !c.is_control()) {
                    skip_escape(code, &mut chars);
                }
            }
            '\u{9b}' => skip_escape('[', &mut chars),
            '\u{90}' | '\u{9d}' | '\u{9e}' | '\u{9f}' => skip_escape(']', &mut chars),
            '\x08' => {
                // In nroff output bold is X<BS>X and underline can occur
                // in either order. Never backspace across a line boundary.
                if !plain.ends_with('\n')
                    && !plain.is_empty()
                    && chars.peek().is_some_and(|c| !c.is_control())
                    && chars.next_if_eq(&'_').is_none()
                {
                    plain.pop();
                }
            }
            '\r' if chars.peek() == Some(&'\n') => {}
            '\r' | '\x0c' => plain.push('\n'),
            '\n' | '\t' => plain.push(c),
            _ if !c.is_control() => plain.push(c),
            _ => {}
        }
    }
    plain
}

fn skip_escape(code: char, chars: &mut Peekable<Chars<'_>>) {
    match code {
        // CSI parameters and intermediate bytes, followed by a final byte.
        '[' => {
            while chars.next_if(|c| (' '..='?').contains(c)).is_some() {}
            chars.next_if(|c| ('@'..='~').contains(c));
        }
        // OSC hyperlinks and other terminal strings end at BEL or ST.
        ']' | 'P' | 'X' | '^' | '_' => {
            while let Some(c) = chars.next_if(|c| *c != '\n') {
                if matches!(c, '\x07' | '\u{9c}')
                    || (c == '\x1b' && chars.next_if_eq(&'\\').is_some())
                {
                    break;
                }
            }
        }
        ' '..='/' => {
            while chars.next_if(|c| (' '..='/').contains(c)).is_some() {}
            chars.next_if(|c| ('0'..='~').contains(c));
        }
        _ => {}
    }
}
