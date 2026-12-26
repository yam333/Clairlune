//! Writing a file whole or not at all: a full disk, a crash or a wrong option
//! never costs the file that was there before.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Writes `path` through `write`. The bytes go to a `.part` file beside it,
/// which takes its name once everything is on disk; if anything fails, `path`
/// is as it was. Devices and pipes are written straight.
pub fn write_whole<T, E: From<io::Error>>(
    path: &Path,
    write: impl FnOnce(&mut BufWriter<File>) -> Result<T, E>,
) -> Result<T, E> {
    let last = path.as_os_str().as_encoded_bytes().last();
    if last.is_some_and(|&b| std::path::is_separator(b.into())) {
        // Windows would make the file without the slash, and then not find it.
        let why = "a file's name can't end with a slash";
        return Err(io::Error::new(io::ErrorKind::InvalidInput, why).into());
    }
    let link = fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink());
    let target = if link {
        // The file it points to, not the link. (One that points nowhere yet
        // is written straight, which makes that file.)
        fs::canonicalize(path).ok()
    } else {
        Some(path.to_path_buf())
    };
    let old = fs::metadata(path).ok();
    if old.is_some() {
        // Fails just as writing it would: a folder, read-only, in use.
        OpenOptions::new().write(true).open(path)?;
    }
    let part = target
        .filter(|_| old.as_ref().is_none_or(fs::Metadata::is_file))
        .and_then(|t| Part::beside(t).ok());
    let Some((part, file)) = part else {
        return finish(File::create(path)?, write);
    };
    if let Some(m) = &old {
        let _ = file.set_permissions(m.permissions());
    }
    let made = finish(file, write)?;
    part.take_its_name(old.is_some())?;
    Ok(made)
}

/// [`write_whole`] for bytes already made.
pub fn write_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_whole(path, |f| f.write_all(bytes))
}

fn finish<T, E: From<io::Error>>(
    file: File,
    write: impl FnOnce(&mut BufWriter<File>) -> Result<T, E>,
) -> Result<T, E> {
    let mut out = BufWriter::new(file);
    let made = write(&mut out)?;
    // Dropping the buffer would lose this error, and with it the file's end.
    out.flush()?;
    Ok(made)
}

/// The file being written; gone when dropped.
struct Part {
    at: PathBuf,
    target: PathBuf,
}

impl Part {
    fn beside(target: PathBuf) -> io::Result<(Part, File)> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = target
            .file_name()
            .ok_or(io::ErrorKind::InvalidInput)?
            .to_string_lossy();
        // Short enough beside a name that is itself as long as they get.
        let mut part: OsString = name.chars().take(40).collect::<String>().into();
        part.push(format!(
            ".{}-{}.part",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let at = target.with_file_name(part);
        let file = File::create_new(&at)?;
        Ok((Part { at, target }, file))
    }

    fn take_its_name(self, replaces: bool) -> io::Result<()> {
        let Err(e) = fs::rename(&self.at, &self.target) else {
            return Ok(());
        };
        // Windows won't rename over a file another program has open, though
        // it may still be written to.
        if replaces && fs::copy(&self.at, &self.target).is_ok() {
            return Ok(());
        }
        Err(e)
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("clairlune-whole-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn a_failed_write_keeps_the_old_file_and_leaves_nothing_behind() {
        let dir = temp("fail");
        let out = dir.join("x.gif");
        for old in [None, Some("mine")] {
            if let Some(old) = old {
                fs::write(&out, old).unwrap();
            }
            let r: io::Result<()> = write_whole(&out, |f| {
                f.write_all(&[7; 100_000])?;
                Err(io::Error::other("no"))
            });
            assert!(r.is_err());
            assert_eq!(fs::read_to_string(&out).ok().as_deref(), old);
            assert_eq!(names(&dir).len(), usize::from(old.is_some()));
        }
        write_bytes(&out, b"new").unwrap();
        assert_eq!(fs::read(&out).unwrap(), b"new");
        assert_eq!(names(&dir), ["x.gif"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn long_names_work_and_impossible_ones_leave_nothing() {
        let dir = temp("names");
        let long = format!("{}.png", "a".repeat(200));
        write_bytes(&dir.join(&long), b"x").unwrap();
        assert_eq!(names(&dir), [long.as_str()]);
        assert!(write_bytes(&dir.join("b".repeat(300)), b"x").is_err());
        assert!(write_bytes(&dir, b"x").is_err(), "a folder");
        assert!(write_bytes(&dir.join("no").join("x"), b"x").is_err());
        assert!(write_bytes(Path::new(""), b"x").is_err());
        assert!(write_bytes(&dir.join("x.png/"), b"x").is_err());
        assert_eq!(names(&dir), [long.as_str()]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_read_only_file_stays_as_it_is() {
        let dir = temp("readonly");
        let out = dir.join("x.png");
        fs::write(&out, "mine").unwrap();
        let writable = fs::metadata(&out).unwrap().permissions();
        let mut locked = writable.clone();
        locked.set_readonly(true);
        fs::set_permissions(&out, locked).unwrap();
        // (Root may write it regardless.)
        if OpenOptions::new().write(true).open(&out).is_err() {
            assert!(write_bytes(&out, b"new").is_err());
            assert_eq!(fs::read(&out).unwrap(), b"mine");
        }
        fs::set_permissions(&out, writable).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn writes_through_links_and_to_devices() {
        let dir = temp("links");
        fs::write(dir.join("real"), "old").unwrap();
        std::os::unix::fs::symlink(dir.join("real"), dir.join("link")).unwrap();
        std::os::unix::fs::symlink(dir.join("later"), dir.join("dangling")).unwrap();
        write_bytes(&dir.join("link"), b"new").unwrap();
        write_bytes(&dir.join("dangling"), b"made").unwrap();
        assert_eq!(fs::read(dir.join("real")).unwrap(), b"new");
        assert_eq!(fs::read(dir.join("later")).unwrap(), b"made");
        assert_eq!(names(&dir), ["dangling", "later", "link", "real"]);
        write_bytes(Path::new("/dev/null"), b"x").unwrap();
        if Path::new("/dev/full").exists() {
            assert!(write_bytes(Path::new("/dev/full"), b"x").is_err());
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
