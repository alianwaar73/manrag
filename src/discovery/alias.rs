//! Resolve redirects against the discovered names, including compressed targets.

use super::Alias;
use crate::ManPage;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

const CODECS: &[(&str, &str)] = &[
    (".gz", "gzip"),
    (".xz", "xz"),
    (".bz2", "bzip2"),
    (".zst", "zstd"),
    (".lzma", "xz"),
    (".Z", "gzip"),
    (".lz", "lzip"),
];

fn codec(name: &str) -> Option<(&'static str, &'static str)> {
    CODECS
        .iter()
        .copied()
        .find(|(suffix, _)| name.ends_with(suffix))
}

pub(super) fn strip_compression(name: &str) -> &str {
    codec(name).map_or(name, |(suffix, _)| &name[..name.len() - suffix.len()])
}

// A standalone .so stub is normally a single short line. Avoid launching a
// decompressor for every installed manual, and cap expansion of untrusted data.
const MAX_STUB_BYTES: u64 = 512;
const MAX_DECODED_BYTES: u64 = 4096;

pub(super) fn redirect(path: &Path, file: File, size: u64) -> io::Result<Option<PathBuf>> {
    if size > MAX_STUB_BYTES {
        return Ok(None);
    }
    let filename = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    let mut bytes = Vec::new();
    if let Some((_, program)) = codec(filename) {
        decode_stub(file, program, &mut bytes)?;
        if bytes.len() as u64 > MAX_DECODED_BYTES {
            return Ok(None);
        }
    } else {
        file.take(MAX_STUB_BYTES + 1).read_to_end(&mut bytes)?;
    }
    parse_redirect(path, &bytes)
}

fn decode_stub(file: File, program: &str, bytes: &mut Vec<u8>) -> io::Result<()> {
    let mut decoder = Command::new(program);
    match program {
        "xz" => decoder.arg("--memlimit-decompress=32MiB"),
        "zstd" => decoder.arg("-M32MB"),
        _ => &mut decoder,
    };
    let mut child = decoder
        .arg("-dc")
        .stdin(file)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| io::Error::new(e.kind(), format!("cannot run {program}: {e}")))?;
    // Drop the pipe before waiting, even when the reader reaches its cap.
    let read = child
        .stdout
        .take()
        .expect("piped decoder output")
        .take(MAX_DECODED_BYTES + 1)
        .read_to_end(bytes);
    let status = child.wait()?;
    read?;
    if bytes.len() as u64 <= MAX_DECODED_BYTES && !status.success() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{program} failed ({status})"),
        ));
    }
    Ok(())
}

fn parse_redirect(path: &Path, bytes: &[u8]) -> io::Result<Option<PathBuf>> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Ok(None);
    };
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with(".\\\""));
    let Some(line) = lines.next() else {
        return Ok(None);
    };
    let mut words = line.split_whitespace();
    if words.next() != Some(".so") || lines.next().is_some() {
        return Ok(None);
    }
    let Some(target) = words.next().map(Path::new) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "missing .so target",
        ));
    };
    if words.next().is_some()
        || !target
            .components()
            .all(|p| matches!(p, Component::Normal(_)))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid .so target",
        ));
    }
    // "man1/ls.1" is relative to the manual tree, "ls.1" to the section.
    let section = path.parent().expect("manual in section directory");
    let base = if target.components().count() == 1 {
        section
    } else {
        section.parent().expect("section in manual root")
    };
    Ok(Some(base.join(target)))
}

pub(super) fn resolve(target: &Path, pages: &[ManPage], aliases: &[Alias]) -> io::Result<PathBuf> {
    let mut current = target;
    'chain: for _ in 0..40 {
        let candidates =
            std::iter::once(current.to_owned()).chain(CODECS.iter().map(|(suffix, _)| {
                let mut path = current.as_os_str().to_owned();
                path.push(suffix);
                PathBuf::from(path)
            }));
        for path in candidates {
            if pages
                .binary_search_by(|page| page.source_path.cmp(&path))
                .is_ok()
            {
                return Ok(path);
            }
            if let Ok(index) = aliases.binary_search_by(|alias| alias.page.source_path.cmp(&path)) {
                current = &aliases[index].target_path;
                continue 'chain;
            }
        }
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "alias target missing or outside scanned sources",
        ));
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "alias cycle or chain too long",
    ))
}
