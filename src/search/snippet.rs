use super::query::Request;

const WIDTH: usize = 280;

/// A window around matching words, cut only on Unicode character boundaries.
pub(super) fn extract(body: &str, req: &Request) -> String {
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars: Vec<char> = flat.chars().collect();
    if chars.len() <= WIDTH {
        return flat;
    }

    let mut start = 0;
    if req.flags.is_empty() {
        // Symbolic mode examples can contain "+x" without spelling out
        // "execute". Prefer a window showing the actual operator, if present.
        let permission = req
            .words
            .iter()
            .any(|s| matches!(s.as_str(), "permission" | "permissions" | "chmod"));
        let mut best = 0;
        for offset in (0..chars.len()).step_by(WIDTH / 3) {
            let offset = offset.min(chars.len() - WIDTH);
            let window = chars[offset..offset + WIDTH]
                .iter()
                .collect::<String>()
                .to_lowercase();
            let matches: usize = req
                .words
                .iter()
                .map(|word| {
                    let symbol = match word.as_str() {
                        "read" => Some("+r"),
                        "write" => Some("+w"),
                        "execute" => Some("+x"),
                        _ => None,
                    };
                    if permission && symbol.is_some_and(|s| window.contains(s)) {
                        3
                    } else {
                        usize::from(window.contains(word.as_str()))
                    }
                })
                .sum();
            if matches > best {
                best = matches;
                start = offset;
            }
        }
    }
    let mut end = start + WIDTH;
    if start > 0 {
        let boundary = start + 32;
        while start < boundary && !chars[start - 1].is_whitespace() {
            start += 1;
        }
    }
    if end < chars.len() {
        while end > start + WIDTH - 64 && !chars[end].is_whitespace() {
            end -= 1;
        }
    }
    let mut snippet = String::new();
    if start > 0 {
        snippet.push('…');
    }
    snippet.extend(&chars[start..end]);
    if end < chars.len() {
        snippet.push('…');
    }
    snippet
}
