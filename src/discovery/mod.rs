//! Discover installed sources without rendering them or changing man-db.
//!
//! A [`Discovery`] separates sources from alternate names. Render each source
//! once, then associate its aliases with the same evidence. Check [`Discovery::issues`]
//! before interpreting an absent path as a deletion.

mod alias;

use crate::ManPage;
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Results in source-path order. A scan may succeed for only some directories.
#[derive(Debug, Default)]
pub struct Discovery {
    /// Distinct regular sources, including separate providers and translations.
    pub pages: Vec<ManPage>,
    /// Alternate lookup names with their final source paths.
    pub aliases: Vec<Alias>,
    /// Unreadable paths, invalid aliases and other incomplete parts of the scan.
    pub issues: Vec<ScanIssue>,
    /// Section directories enumerated to completion. Individual failed entries
    /// are still protected by [`Self::issues`] during incremental deletion.
    pub scanned_sections: BTreeSet<PathBuf>,
}

/// A symbolic link or a small roff `.so` redirect to another discovered page.
///
/// Discovery checks files up to 512 bytes on disk for standalone redirects.
/// For compressed candidates it reads at most 4 KiB plus one sentinel byte
/// from a local decoder. Larger files are treated as ordinary sources.
#[derive(Debug, PartialEq, Eq)]
pub struct Alias {
    /// Name, section, locale and path of the alias itself.
    pub page: ManPage,
    /// Final source path in [`Discovery::pages`], after resolving the chain.
    pub target_path: PathBuf,
}

/// A failure associated with a particular source or directory.
#[derive(Debug)]
pub struct ScanIssue {
    /// Path at which discovery failed.
    pub path: PathBuf,
    /// Underlying filesystem, decompressor or alias resolution error.
    pub error: io::Error,
}

/// Ask `manpath` for the installed roots and scan them with [`discover_in`].
///
/// # Errors
///
/// Returns an error if `manpath` cannot run, fails or returns no usable roots.
/// Per-path failures are reported in [`Discovery::issues`].
///
/// ```no_run
/// let scan = manrag::discovery::discover()?;
/// println!("{} sources, {} aliases", scan.pages.len(), scan.aliases.len());
/// for issue in scan.issues {
///     eprintln!("{:?}: {}", issue.path, issue.error);
/// }
/// # Ok::<(), std::io::Error>(())
/// ```
pub fn discover() -> io::Result<Discovery> {
    let output = Command::new("manpath")
        .output()
        .map_err(|e| io::Error::new(e.kind(), format!("cannot run manpath: {e}")))?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "manpath failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(discover_in(parse_roots(&output.stdout)?))
}

fn parse_roots(stdout: &[u8]) -> io::Result<Vec<PathBuf>> {
    let paths = OsStr::from_bytes(stdout.strip_suffix(b"\n").unwrap_or(stdout));
    let roots = std::env::split_paths(paths)
        .filter(|path| !path.as_os_str().is_empty())
        .collect::<Vec<_>>();
    if roots.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "manpath returned no roots",
        ));
    }
    Ok(roots)
}

/// Discover `man<section>` and `<locale>/man<section>` trees under explicit roots.
///
/// Equivalent roots are scanned once. Directory symlinks below a root are
/// skipped. A file alias must resolve to a source in the scanned set.
/// Only small files are inspected for standalone roff redirects. Compressed
/// candidates use a local decoder with bounded output (see [`Alias`]).
///
/// ```
/// # use std::fs;
/// let root = std::env::temp_dir().join(format!("manrag-doc-{}", std::process::id()));
/// # fs::create_dir(&root)?;
/// # fs::create_dir(root.join("man3"))?;
/// # fs::write(root.join("man3/printf.3p"), b".TH PRINTF 3P\n")?;
/// let scan = manrag::discovery::discover_in([&root, &root]);
/// assert!(scan.issues.is_empty());
/// assert_eq!(scan.pages.len(), 1);
/// assert_eq!(scan.pages[0].page_name, "printf");
/// assert_eq!(scan.pages[0].manual_section, "3p");
/// # fs::remove_dir_all(root)?;
/// # Ok::<(), std::io::Error>(())
/// ```
pub fn discover_in(roots: impl IntoIterator<Item = impl AsRef<Path>>) -> Discovery {
    let mut scan = Discovery::default();
    let mut canonical = BTreeSet::new();
    for root in roots {
        let root = root.as_ref();
        match root.canonicalize() {
            Ok(path) => {
                canonical.insert(path);
            }
            Err(error) => scan.issues.push(ScanIssue {
                path: root.into(),
                error,
            }),
        }
    }
    for root in &canonical {
        // A locale may itself be listed as a root. Its parent already
        // discovers it with the correct locale attached.
        if root.parent().is_some_and(|p| canonical.contains(p))
            && root
                .file_name()
                .and_then(OsStr::to_str)
                .is_some_and(valid_locale)
        {
            continue;
        }
        scan.walk(root, None, None);
    }
    scan.pages.sort_by(|a, b| a.source_path.cmp(&b.source_path));
    scan.aliases
        .sort_by(|a, b| a.page.source_path.cmp(&b.page.source_path));
    scan.resolve_aliases();
    scan.issues.sort_by(|a, b| a.path.cmp(&b.path));
    scan
}

impl Discovery {
    // Traverse at most a locale and a section directory below each root.
    fn walk(&mut self, dir: &Path, locale: Option<&str>, section: Option<&str>) {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(error) => {
                self.issues.push(ScanIssue {
                    path: dir.into(),
                    error,
                });
                return;
            }
        };
        let mut complete = true;
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    complete = false;
                    self.issues.push(ScanIssue {
                        path: dir.into(),
                        error,
                    });
                    continue;
                }
            };
            let path = entry.path();
            if let Err(error) = self.visit(&path, locale, section) {
                self.issues.push(ScanIssue { path, error });
            }
        }
        if section.is_some() && complete {
            self.scanned_sections.insert(dir.into());
        }
    }

    fn visit(
        &mut self,
        path: &Path,
        locale: Option<&str>,
        section: Option<&str>,
    ) -> io::Result<()> {
        let Some(name) = path.file_name().and_then(OsStr::to_str) else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "non-UTF-8 manual entry",
            ));
        };
        let metadata = path.symlink_metadata()?;
        let Some(section) = section else {
            if metadata.is_dir() {
                if let Some(section) = name.strip_prefix("man").filter(|s| valid_section(s)) {
                    self.walk(path, locale, Some(section));
                } else if locale.is_none() && valid_locale(name) {
                    self.walk(path, Some(name), None);
                }
            }
            return Ok(());
        };

        let Some((page_name, manual_section)) = parse_name(name, section) else {
            return Ok(());
        };
        let target = if metadata.is_symlink() {
            Some(path.canonicalize()?)
        } else if metadata.is_file() {
            alias::redirect(path, File::open(path)?, metadata.len())?
        } else {
            return Ok(());
        };
        let page = ManPage {
            page_name: page_name.into(),
            manual_section: manual_section.into(),
            source_path: path.into(),
            locale: locale.map(str::to_owned),
            source_fingerprint: format!(
                "{}:{}:{}:{}:{}:{}:{}",
                metadata.dev(),
                metadata.ino(),
                metadata.len(),
                metadata.mtime(),
                metadata.mtime_nsec(),
                metadata.ctime(),
                metadata.ctime_nsec()
            ),
        };
        if let Some(target_path) = target {
            self.aliases.push(Alias { page, target_path });
        } else {
            self.pages.push(page);
        }
        Ok(())
    }

    fn resolve_aliases(&mut self) {
        // Only use paths from the scan. Never open a path supplied by roff text.
        let aliases = std::mem::take(&mut self.aliases);
        let resolved: Vec<_> = aliases
            .iter()
            .map(|a| alias::resolve(&a.target_path, &self.pages, &aliases))
            .collect();
        for (alias, result) in aliases.into_iter().zip(resolved) {
            match result {
                Ok(target_path) => self.aliases.push(Alias {
                    target_path,
                    ..alias
                }),
                Err(error) => self.issues.push(ScanIssue {
                    path: alias.page.source_path,
                    error,
                }),
            }
        }
    }
}

fn valid_locale(name: &str) -> bool {
    let language = name.split(['_', '.', '@', '-']).next().unwrap_or_default();
    (language.len() == 2 || language.len() == 3 || language == "C")
        && language.bytes().all(|c| c.is_ascii_alphabetic())
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.@-".contains(&c))
}

fn valid_section(section: &str) -> bool {
    (section.starts_with(|c: char| c.is_ascii_digit()) || matches!(section, "n" | "l"))
        && section.bytes().all(|c| c.is_ascii_alphanumeric())
}

fn parse_name<'a>(name: &'a str, directory: &str) -> Option<(&'a str, &'a str)> {
    let stem = alias::strip_compression(name);
    let (page, section) = stem.rsplit_once('.')?;
    if page.is_empty()
        || page.starts_with(['-', '.'])
        || !section.starts_with(directory)
        || !valid_section(section)
        || !page
            .chars()
            .all(|c| c.is_alphanumeric() || "_-.+@:[%]".contains(c))
    {
        return None;
    }
    Some((page, section))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manpath_ignores_empty_components_and_preserves_raw_paths() {
        let roots = parse_roots(b":/usr/share/man::/custom/\xff:\n").unwrap();
        assert_eq!(roots.len(), 2);
        assert_eq!(roots[0], Path::new("/usr/share/man"));
        assert_eq!(roots[1].as_os_str().as_bytes(), b"/custom/\xff");
        assert_eq!(
            parse_roots(b":\n").unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }
}
