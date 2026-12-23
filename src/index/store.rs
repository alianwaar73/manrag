//! Private storage and atomic publication of completed local index builds.

use std::env;
use std::fs::{self, DirBuilder, File};
use std::io;
use std::os::unix::fs::{symlink, DirBuilderExt, MetadataExt};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Resolve the per-user data directory without creating it.
///
/// Relative or empty XDG values fall back to `$HOME/.local/share/manrag`.
/// An explicit data directory can instead be passed directly to [`Staging::begin`].
pub fn default_data_dir() -> io::Result<PathBuf> {
    data_dir(
        env::var_os("XDG_DATA_HOME").map(PathBuf::from),
        env::var_os("HOME").map(PathBuf::from),
    )
}

fn data_dir(xdg: Option<PathBuf>, home: Option<PathBuf>) -> io::Result<PathBuf> {
    let base = xdg
        .filter(|p| p.is_absolute())
        .or_else(|| {
            home.filter(|p| p.is_absolute())
                .map(|p| p.join(".local/share"))
        })
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "set XDG_DATA_HOME or HOME, or provide an explicit data directory",
            )
        })?;
    Ok(base.join("manrag"))
}

fn check_location(path: &Path) -> io::Result<()> {
    // A linked worktree has a .git file, a standard checkout has .git/HEAD.
    if path.starts_with("/usr/share/man")
        || path.ancestors().any(|p| {
            let git = p.join(".git");
            git.is_file() || git.join("HEAD").is_file()
        })
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "choose a data directory outside Git and /usr/share/man",
        ));
    }
    Ok(())
}

fn private_root(data: &Path) -> io::Result<PathBuf> {
    if data.as_os_str().is_empty() || data.components().any(|c| c == Component::ParentDir) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a data directory without '..'",
        ));
    }
    let data = std::path::absolute(data)?;
    check_location(&data)?;
    let mut ancestor = data.as_path();
    while !ancestor.try_exists()? {
        ancestor = ancestor
            .parent()
            .ok_or_else(|| io::Error::other("missing data directory root"))?;
    }
    check_location(&ancestor.canonicalize()?)?;
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&data)?;
    let data = data.canonicalize()?;
    check_location(&data)?;
    let owner = fs::metadata("/proc/self")?.uid();
    let parent = data.metadata()?;
    if parent.uid() != owner || parent.mode() & 0o022 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("expected a user-owned data directory without group or public write access at {data:?}"),
        ));
    }
    let root = data.join("index");
    match DirBuilder::new().mode(0o700).create(&root) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    let meta = root.symlink_metadata()?;
    if !meta.is_dir() || meta.mode() & 0o077 != 0 || meta.uid() != owner {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("expected a private, user-owned index directory at {root:?}"),
        ));
    }
    Ok(root)
}

/// Resolve the currently published generation, without creating any files.
///
/// Only a single relative generation name is valid. Never follow a pointer
/// outside the index root, including when cleaning up after a rebuild.
pub fn current(data: &Path) -> io::Result<PathBuf> {
    current_at(&data.join("index"))
}

fn current_at(root: &Path) -> io::Result<PathBuf> {
    if !root.symlink_metadata()?.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid index directory",
        ));
    }
    let name = fs::read_link(root.join("current"))?;
    let valid = name
        .to_str()
        .and_then(|s| s.strip_prefix("gen-"))
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()));
    let path = root.join(name);
    if !valid
        || !path.symlink_metadata().is_ok_and(|m| m.is_dir())
        || !path
            .join(".manrag-generation")
            .symlink_metadata()
            .is_ok_and(|m| m.is_file())
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid index generation",
        ));
    }
    Ok(path)
}

/// One lock spans discovery, the choice of build strategy and the commit.
pub(super) struct BuildLock {
    root: PathBuf,
    pub(super) previous: Option<PathBuf>,
    directory: File,
}

impl BuildLock {
    pub(super) fn acquire(data: &Path) -> io::Result<Self> {
        let root = private_root(data)?;
        let lock = File::open(&root)?;
        lock.try_lock().map_err(|error| match error {
            std::fs::TryLockError::WouldBlock => {
                io::Error::new(io::ErrorKind::WouldBlock, "another index build is running")
            }
            std::fs::TryLockError::Error(error) => error,
        })?;
        // Install the guard before reading metadata so errors also unlock.
        let mut guard = Self {
            root,
            previous: None,
            directory: lock,
        };
        guard.previous = match current_at(&guard.root) {
            Ok(path) => Some(path),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        Ok(guard)
    }
}

impl Drop for BuildLock {
    fn drop(&mut self) {
        // A concurrent fork can briefly share this open file description.
        // Closing only our descriptor would leave the child holding the lock.
        let _ = self.directory.unlock();
    }
}

/// Exclusive build lease. Dropping it before publication removes the unfinished build.
pub struct Staging {
    lock: BuildLock,
    path: PathBuf,
    published: bool,
}

impl Staging {
    /// Reserve an empty directory while keeping the previous generation readable.
    /// A second writer fails immediately. Replacing an existing index requires `rebuild`.
    pub fn begin(data: &Path, rebuild: bool) -> io::Result<Self> {
        let lock = BuildLock::acquire(data)?;
        if !rebuild && lock.previous.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "index already exists",
            ));
        }
        Self::with_lock(lock)
    }

    pub(super) fn with_lock(lock: BuildLock) -> io::Result<Self> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos();
        let path = lock.root.join(format!("gen-{stamp}"));
        DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self {
            lock,
            path,
            published: false,
        })
    }

    /// Directory in which to create, commit and verify the candidate index.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Atomically select the verified build. Returns the path of the new generation.
    pub fn publish(mut self) -> io::Result<PathBuf> {
        File::create_new(self.path.join(".manrag-generation"))?;
        let name = self.path.file_name().expect("generation directory");
        let next = self.path.with_extension("next");
        symlink(name, &next)?;
        if let Err(error) = fs::rename(&next, self.lock.root.join("current")) {
            let _ = fs::remove_file(next);
            return Err(error);
        }
        self.published = true;
        if let Some(old) = &self.lock.previous {
            // Publication succeeded. Cleanup failure must not report a failed rebuild.
            if let Err(error) = fs::remove_dir_all(old) {
                eprintln!("manrag: could not remove old generation {old:?}: {error}");
            }
        }
        Ok(self.path.clone())
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        if !self.published {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropping_writer_releases_lock_even_with_a_duplicate_descriptor() -> io::Result<()> {
        let data = env::temp_dir().join(format!("manrag-lock-test-{}", std::process::id()));
        DirBuilder::new().mode(0o700).create(&data)?;
        let first = BuildLock::acquire(&data)?;
        // Model the descriptor inherited by a child between fork and exec.
        let inherited = first.directory.try_clone()?;
        assert!(
            matches!(BuildLock::acquire(&data), Err(e) if e.kind() == io::ErrorKind::WouldBlock)
        );
        drop(first);
        let second = BuildLock::acquire(&data).map(drop);
        drop(inherited);
        fs::remove_dir_all(&data)?;
        second
    }

    #[test]
    fn absolute_xdg_takes_priority_over_home() {
        let home = Some(PathBuf::from("/user"));
        assert_eq!(
            data_dir(Some("/data".into()), home.clone()).unwrap(),
            Path::new("/data/manrag")
        );
        for xdg in [None, Some("".into()), Some("relative".into())] {
            assert_eq!(
                data_dir(xdg, home.clone()).unwrap(),
                Path::new("/user/.local/share/manrag")
            );
        }
        assert!(data_dir(None, None).is_err());
    }
}
