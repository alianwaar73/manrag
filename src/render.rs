//! Format one local manual at a time with Ubuntu's man-db tools.

use crate::{normalize::normalize, ManPage};
use std::ffi::OsStr;
use std::io::{self, Read, Write};
use std::process::{Command, Stdio};
use std::thread;

/// Maximum bytes accepted separately for decoded roff and formatter output.
pub const MAX_PAGE_BYTES: usize = 4 * 1024 * 1024;

/// Render a regular source from [`crate::discovery::Discovery::pages`].
///
/// Use the resolved target for an alias. The formatter receives the checked
/// source on stdin, so it cannot reopen a different version of the page.
/// The result is normalized UTF-8 text ready for section detection.
///
/// # Errors
///
/// Returns a path-qualified error for an inaccessible, empty, unsafe or
/// oversized source, a missing tool, a timeout or a failed formatter.
/// Requires `man` from man-db and the local `timeout` utility.
///
/// ```no_run
/// let scan = manrag::discovery::discover()?;
/// if let Some(page) = scan.pages.iter().find(|p| p.page_name == "grep" && p.manual_section == "1") {
///     let text = manrag::render::render(page)?;
///     println!("{}({}) contains {} lines", page.page_name, page.manual_section, text.lines().count());
/// }
/// # Ok::<(), std::io::Error>(())
/// ```
pub fn render(page: &ManPage) -> io::Result<String> {
    render_with(page, OsStr::new("man"))
        .map_err(|error| io::Error::new(error.kind(), format!("{:?}: {error}", page.source_path)))
}

fn render_with(page: &ManPage, formatter: &OsStr) -> io::Result<String> {
    let path = &page.source_path;
    if !path.is_absolute() || path.canonicalize()? != *path || !path.symlink_metadata()?.is_file() {
        return Err(invalid("expected a canonical regular manual source"));
    }

    // Recode by path first. Passing unexamined roff to man -l can cause
    // man-db to follow .so directives outside the discovered manual tree.
    let mut decode = command(formatter);
    decode.args(["-l", "-R", "UTF-8", "--"]).arg(path);
    let source = capture(decode, "decode", None)?;
    check_source(&source)?;

    let mut format = command(formatter);
    format.args([
        "-l", "-P", "cat", "--nh", "--nj", "-E", "UTF-8", "-p", "t", "--", "-",
    ]);
    let rendered = capture(format, "format", Some(source))?;
    let text = normalize(&rendered);
    if text.is_empty() {
        return Err(invalid("formatter produced no manual text"));
    }
    Ok(text)
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn check_source(source: &str) -> io::Result<()> {
    if source.trim().is_empty() || source.contains('\0') {
        return Err(invalid("empty or binary manual source"));
    }
    let mut has_structure = false;
    for line in source.lines() {
        let Some(request) = line.trim_start().strip_prefix(['.', '\'']) else {
            continue;
        };
        match request.split_whitespace().next() {
            Some("so" | "mso" | "pso" | "sy" | "pi" | "open" | "opena" | "nx") => {
                return Err(invalid(
                    "external roff request in source; use a resolved manual",
                ));
            }
            Some("TH" | "SH" | "Dt" | "Sh" | "Dd") => has_structure = true,
            _ => {}
        }
    }
    if !has_structure {
        return Err(invalid("missing man or mdoc title and section macros"));
    }
    Ok(())
}

fn command(formatter: &OsStr) -> Command {
    // Keep user-supplied pager, preprocessor and groff options out of ingestion.
    // timeout also bounds work before the formatter emits its first byte.
    let mut command = Command::new("timeout");
    command
        .args(["--kill-after=1s", "10s"])
        .arg(formatter)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C.UTF-8")
        .env("MANWIDTH", "88")
        .env("GROFF_NO_SGR", "1")
        .current_dir("/")
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    command
}

fn capture(mut command: Command, stage: &str, input: Option<String>) -> io::Result<String> {
    command.stdin(if input.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    let mut child = command.spawn().map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("cannot start timeout for man {stage}: {e}"),
        )
    })?;

    // A large page can fill both pipes. Feed the input while draining stdout,
    // and close the read end before waiting if the byte limit is exceeded.
    let writer = input.map(|source| {
        let mut stdin = child.stdin.take().expect("piped formatter input");
        thread::spawn(move || stdin.write_all(source.as_bytes()))
    });
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .expect("piped formatter output")
        .take(MAX_PAGE_BYTES as u64 + 1)
        .read_to_end(&mut bytes);
    let status = child.wait();
    let written = writer.map(|thread| thread.join().expect("formatter input thread"));
    read?;
    let status = status?;
    if bytes.len() > MAX_PAGE_BYTES {
        return Err(invalid("manual exceeds the 4 MiB processing limit"));
    }
    match status.code() {
        Some(0) => {}
        Some(124 | 137) => {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!("man {stage} timed out"),
            ))
        }
        Some(127) => {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "man formatter not found",
            ))
        }
        _ => return Err(io::Error::other(format!("man {stage} failed ({status})"))),
    }
    if let Some(result) = written {
        result?;
    }
    String::from_utf8(bytes).map_err(|_| invalid("man returned invalid UTF-8"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_formatter_is_an_explicit_error() {
        let missing = command(OsStr::new("/nonexistent/manrag-missing-man"));
        let error = capture(missing, "decode", None).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(error.to_string().contains("man formatter"));
    }

    #[test]
    fn expanded_output_is_bounded_even_with_a_small_input() {
        let mut large = command(OsStr::new("head"));
        large
            .arg("-c")
            .arg((MAX_PAGE_BYTES + 1).to_string())
            .arg("/dev/zero");
        let error = capture(large, "format", Some("small".into())).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert!(error.to_string().contains("limit"));
    }
}
