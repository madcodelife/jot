//! Moving every note to another folder (the settings' "Move to iCloud Drive"), never over a note there.

use std::fs;
use std::io;
use std::path::Path;

use crate::{ATTACHMENTS, Entry, Store, StoreError, clean_title, lock, retry};

/// What [`Store::move_into`] did with each note.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Moved {
    /// Notes moved under their own title.
    pub moved: Vec<String>,
    /// Notes moved under another title, `(title, new title)`: the folder had a different note of theirs
    /// (`Title 2`, `Title 3`…, as the sync services name a copy).
    pub renamed: Vec<(String, String)>,
    /// Notes left where they were because the folder has the very same note (the same text).
    pub same: Vec<String>,
    /// Notes left where they were, `(title, why)`: not downloaded yet, or the move failed.
    pub failed: Vec<(String, String)>,
    /// Images of the `attachments` folder left where they were, `(file name, why)`: not downloaded yet, the move
    /// failed, or the folder has another file of that name (the notes' links name it, so it is not renamed).
    pub attachments_left: Vec<(String, String)>,
}

impl Store {
    /// Moves every note of this folder into `to`, keeping its file (dates, frontmatter) as it is. A note never
    /// replaces one there: when `to` has its title, the same text is left here (`same`), another text moves in
    /// under the next free title (`renamed`). The `attachments` folder's images go along under their own names, so
    /// the notes' links still find them (one the folder has already, the same bytes, is left out; another file of
    /// its name keeps it here: `attachments_left`). Other files that are not notes stay. A note not downloaded yet is moved
    /// as it is when the move is a rename, else left (`failed`). A locked note moves locked: its flag is cleared
    /// for the move (the system refuses to move a file with it) and set again where it lands; one locked in Finder
    /// only gets `locked: true` in its frontmatter first, so a sync service that drops the flag keeps the lock.
    pub fn move_into(&self, to: &Store) -> Result<Moved, StoreError> {
        let mut report = Moved::default();
        if to.root == self.root {
            return Ok(report);
        }
        for entry in self.entries()? {
            let title = entry.title.clone();
            match self.move_one(&entry, to) {
                Ok(Placed::Moved) => report.moved.push(title),
                Ok(Placed::Renamed(new)) => report.renamed.push((title, new)),
                Ok(Placed::Same) => report.same.push(title),
                Err(error) => report.failed.push((title, error.to_string())),
            }
        }
        self.move_attachments(to, &mut report)?;
        Ok(report)
    }

    /// Moves the images of the `attachments` folder into `to`'s, each under its own name, never over a file there.
    fn move_attachments(&self, to: &Store, report: &mut Moved) -> Result<(), StoreError> {
        let from = self.root.join(ATTACHMENTS);
        let files = match retry(|| fs::read_dir(&from)) {
            Ok(files) => files,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.into()),
        };
        let dest = to.root.join(ATTACHMENTS);
        for file in files {
            let file = file?;
            let Ok(name) = file.file_name().into_string() else {
                continue;
            };
            // Hidden files: a temporary one of a save, an older iCloud Drive's placeholder (moved once downloaded).
            if name.starts_with('.') || !file.file_type()?.is_file() {
                continue;
            }
            fs::create_dir_all(&dest)?;
            if let Err(error) = move_attachment(self, &file.path(), to, &dest.join(&name)) {
                report.attachments_left.push((name, error.to_string()));
            }
        }
        // The folder goes too once it is empty.
        let _ = fs::remove_dir(&from);
        Ok(())
    }

    fn move_one(&self, entry: &Entry, to: &Store) -> Result<Placed, StoreError> {
        if entry.placeholder.is_some() {
            self.cloud.download(&entry.path);
            return Err(StoreError::NotDownloaded);
        }
        let locked = lock::has_flag(&entry.path)?;
        if locked {
            self.settle_lock_of(entry)?;
        }
        for n in 1..=1000 {
            let title = if n == 1 {
                entry.title.clone()
            } else {
                clean_title(&format!("{} {n}", entry.title))?
            };
            match to.find(&title)? {
                // A copy moved before (a move cut short) is the same note too.
                Some(existing) if same_text(self, &entry.path, to, &existing.path) => {
                    return Ok(Placed::Same);
                }
                Some(_) => {}
                None => match move_file(self, &entry.path, to, &to.path_for(&title), locked) {
                    Ok(()) if n == 1 => return Ok(Placed::Moved),
                    Ok(()) => return Ok(Placed::Renamed(title)),
                    // Taken between the look and the move.
                    Err(StoreError::AlreadyExists) => {}
                    Err(error) => return Err(error),
                },
            }
        }
        Err(StoreError::AlreadyExists)
    }
}

enum Placed {
    Moved,
    Renamed(String),
    Same,
}

/// Whether two note files hold the same text (both readable here).
fn same_text(from: &Store, a: &Path, to: &Store, b: &Path) -> bool {
    match (
        retry(|| from.cloud.read(a)).ok().flatten(),
        retry(|| to.cloud.read(b)).ok().flatten(),
    ) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// Moves the image `from` to `dest`, never over a file there: the same bytes there already, it is removed here.
fn move_attachment(store: &Store, from: &Path, to: &Store, dest: &Path) -> Result<(), StoreError> {
    match rename_new(from, dest) {
        Ok(()) => return Ok(()),
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error.into()),
    }
    let bytes = match retry(|| store.cloud.read_bytes(from))? {
        Some(bytes) => bytes,
        None => {
            store.cloud.download(from);
            return Err(StoreError::NotDownloaded);
        }
    };
    if dest.exists() {
        if retry(|| to.cloud.read_bytes(dest))
            .ok()
            .flatten()
            .as_deref()
            == Some(&bytes[..])
        {
            fs::remove_file(from)?;
            return Ok(());
        }
        return Err(StoreError::AlreadyExists);
    }
    let metadata = retry(|| fs::metadata(from))?;
    let mut temp = tempfile::Builder::new()
        .prefix(".jot-")
        .suffix(".tmp")
        .tempfile_in(dest.parent().unwrap_or(&to.root))?;
    io::Write::write_all(&mut temp, &bytes)?;
    temp.as_file().sync_all()?;
    temp.as_file().set_modified(metadata.modified()?)?;
    temp.persist_noclobber(dest).map_err(|error| {
        if error.error.kind() == io::ErrorKind::AlreadyExists {
            StoreError::AlreadyExists
        } else {
            StoreError::Io(error.error)
        }
    })?;
    fs::remove_file(from)?;
    Ok(())
}

/// Moves the note file `from` to `dest`, never over a file there (`AlreadyExists`). Within a volume it is a
/// rename (a note not downloaded moves as it is); across volumes its text is written anew (dates kept) and the
/// old file removed. A `locked` file (the flag) has it cleared for the move and set again on the file that is left:
/// the moved one, or the one still here when the move fails.
fn move_file(
    store: &Store,
    from: &Path,
    to: &Store,
    dest: &Path,
    locked: bool,
) -> Result<(), StoreError> {
    if !locked {
        return move_unlocked(store, from, to, dest);
    }
    lock::set_flag(from, false)?;
    match move_unlocked(store, from, to, dest) {
        Ok(()) => {
            lock::set_flag(dest, true)?;
            Ok(())
        }
        Err(error) => {
            if from.exists() {
                let _ = lock::set_flag(from, true);
            }
            // A copy made before the failure (across volumes) is the locked note too; a note that was there
            // already (`AlreadyExists`) is another one.
            if !matches!(error, StoreError::AlreadyExists) && dest.exists() {
                let _ = lock::set_flag(dest, true);
            }
            Err(error)
        }
    }
}

fn move_unlocked(store: &Store, from: &Path, to: &Store, dest: &Path) -> Result<(), StoreError> {
    match rename_new(from, dest) {
        Ok(()) => return Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            return Err(StoreError::AlreadyExists);
        }
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {}
        Err(error) => return Err(error.into()),
    }
    let content = match retry(|| store.cloud.read(from))? {
        Some(content) => content,
        None => {
            store.cloud.download(from);
            return Err(StoreError::NotDownloaded);
        }
    };
    let metadata = retry(|| fs::metadata(from))?;
    to.write_file(dest, &content, None, None)?;
    fs::File::options()
        .write(true)
        .open(dest)?
        .set_modified(metadata.modified()?)?;
    fs::remove_file(from)?;
    Ok(())
}

/// Renames `from` to `to`, failing with `AlreadyExists` rather than replace a file there.
#[cfg(target_os = "macos")]
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use std::ffi::CString;
    use std::os::raw::{c_char, c_int, c_uint};
    use std::os::unix::ffi::OsStrExt as _;

    /// `<stdio.h>`: fail with `EEXIST` when `to` exists.
    const RENAME_EXCL: c_uint = 0x0000_0004;
    unsafe extern "C" {
        fn renamex_np(from: *const c_char, to: *const c_char, flags: c_uint) -> c_int;
    }
    let from = CString::new(from.as_os_str().as_bytes())?;
    let to = CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: two NUL-terminated paths that live through the call.
    if unsafe { renamex_np(from.as_ptr(), to.as_ptr(), RENAME_EXCL) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(target_os = "macos"))]
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    if fs::symlink_metadata(to).is_ok() {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists));
    }
    fs::rename(from, to)
}
