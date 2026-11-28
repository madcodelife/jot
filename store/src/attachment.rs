//! Images in notes: the files a note's `![](attachments/…)` links point to.
//!
//! A pasted or dropped image is saved in the `attachments` folder inside the notes folder, named after its note and
//! the time it came in (`Groceries 2026-11-28 09.15.03.png`, numbered when taken: `… 2.png`), and the note links to
//! it with a relative link (`attachments/Groceries%202026-11-28%2009.15.03.png`), so the notes folder stays plain
//! Markdown that other editors show as well. The folder is not a note: the listing and the watcher look at the notes
//! folder's own files only, and an iCloud placeholder is only ever a note's when its name ends in `.md.icloud`.
//!
//! Saving checks the note's lock as every write does: a locked note takes no image. Moving a note to the trash
//! leaves its images where they are.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Component, Path, PathBuf};

use jiff::civil::DateTime;

use crate::{Store, StoreError, retry};

/// The folder inside the notes folder that images are saved in.
pub const ATTACHMENTS: &str = "attachments";

/// The largest image read back for showing (`Store::attachment`), in bytes.
const MAX_SHOWN_BYTES: u64 = 32 * 1024 * 1024;

/// The extensions of the image files a note shows and a drop saves, lowercase.
const IMAGE_EXTENSIONS: [&str; 9] = [
    "png", "jpg", "jpeg", "gif", "webp", "heic", "tif", "tiff", "bmp",
];

/// An image saved for a note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    /// The file's name in the attachments folder.
    pub name: String,
    /// The link to it from a note: `attachments/<name>`, URL-encoded (`%20` for a space).
    pub link: String,
}

/// Whether `name` (a file name or a path) has an image's extension (`IMAGE_EXTENSIONS`), in any case.
pub fn is_image_name(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| IMAGE_EXTENSIONS.iter().any(|i| e.eq_ignore_ascii_case(i)))
}

impl Store {
    /// Saves `bytes`, an image, for the note titled `note` (an `extension` like `png`, without the dot) in the
    /// attachments folder, made if missing, written atomically, and returns where it went and the link to it. Its
    /// name is the note's title and `at` (`<title> <yyyy-MM-dd HH.mm.ss>.<extension>`), numbered when taken. Fails
    /// with `NotFound` for a missing note, `Locked` for a locked one (nothing saved), and with an I/O error of kind
    /// `InvalidInput` for an extension that is not an image's.
    pub fn save_attachment(
        &self,
        note: &str,
        bytes: &[u8],
        extension: &str,
        at: DateTime,
    ) -> Result<Attachment, StoreError> {
        let extension = extension.trim_start_matches('.').to_ascii_lowercase();
        if !IMAGE_EXTENSIONS.contains(&extension.as_str()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("not an image: .{extension}"),
            )
            .into());
        }
        let entry = self.entry(note)?;
        self.ensure_unlocked(&entry, None)?;
        let folder = self.root.join(ATTACHMENTS);
        fs::create_dir_all(&folder)?;
        let stem = format!("{} {}", entry.title, at.strftime("%Y-%m-%d %H.%M.%S"));
        let mut file = tempfile::Builder::new()
            .prefix(".jot-")
            .suffix(".tmp")
            .tempfile_in(&folder)?;
        file.write_all(bytes)?;
        file.as_file().sync_all()?;
        for n in 1..1000 {
            let name = if n == 1 {
                format!("{stem}.{extension}")
            } else {
                format!("{stem} {n}.{extension}")
            };
            match file.persist_noclobber(folder.join(&name)) {
                Ok(_) => {
                    let link = format!("{ATTACHMENTS}/{}", encode_link(&name));
                    return Ok(Attachment { name, link });
                }
                Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
                    file = error.file;
                }
                Err(error) => return Err(error.error.into()),
            }
        }
        Err(StoreError::AlreadyExists)
    }

    /// Saves a copy of the image file at `source` for the note titled `note`, as `save_attachment` does, keeping its
    /// extension. Fails as `save_attachment` does, and with an I/O error of kind `InvalidInput` for a file whose
    /// name is not an image's.
    pub fn attach_file(
        &self,
        note: &str,
        source: &Path,
        at: DateTime,
    ) -> Result<Attachment, StoreError> {
        let extension = source
            .extension()
            .and_then(|e| e.to_str())
            .filter(|_| is_image_name(&source.to_string_lossy()))
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("not an image: {}", source.display()),
                )
            })?;
        // Locked or missing: refused before the file is read.
        self.ensure_unlocked(&self.entry(note)?, None)?;
        let bytes = retry(|| fs::read(source))?;
        self.save_attachment(note, &bytes, extension, at)
    }

    /// The image a note's link points to (`attachments/Groceries%20….png`, relative to the notes folder), read
    /// without waiting for iCloud Drive: `None` when it is not on this Mac (it is asked for), is missing, is larger
    /// than 32 MB, is no image, or the link leaves the notes folder (an absolute path, `..`, a URL).
    pub fn attachment(&self, link: &str) -> Result<Option<Vec<u8>>, StoreError> {
        let Some(path) = self.attachment_path(link) else {
            return Ok(None);
        };
        let metadata = match retry(|| fs::metadata(&path)) {
            Ok(metadata) if metadata.is_file() => metadata,
            Ok(_) => return Ok(None),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        if metadata.len() > MAX_SHOWN_BYTES {
            return Ok(None);
        }
        if self.cloud.is_dataless(&path, &metadata) {
            self.cloud.download(&path);
            return Ok(None);
        }
        match retry(|| self.cloud.read_bytes(&path)) {
            Ok(Some(bytes)) => Ok(Some(bytes)),
            Ok(None) => {
                self.cloud.download(&path);
                Ok(None)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// Where a note's relative link to an image points, if it stays in the notes folder and names an image.
    fn attachment_path(&self, link: &str) -> Option<PathBuf> {
        let link = link.trim();
        // A URL (`https:`, `file:`, `data:`) or a path from the root is not a note's own image.
        if link.contains(':') || link.starts_with('/') || link.starts_with('\\') {
            return None;
        }
        let link = link.split(['?', '#']).next().unwrap_or_default();
        let relative = PathBuf::from(decode_link(link)?);
        let plain = relative
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
        (plain && is_image_name(link)).then(|| self.root.join(relative))
    }
}

/// `name` as a link's path: `%`, spaces, brackets, `<`, `>`, `#`, `?` and control characters percent-encoded, the rest
/// (letters of any script included) as it is.
pub fn encode_link(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if matches!(c, '%' | ' ' | '(' | ')' | '<' | '>' | '[' | ']' | '#' | '?') || c.is_control()
        {
            let mut buffer = [0; 4];
            for byte in c.encode_utf8(&mut buffer).bytes() {
                out.push_str(&format!("%{byte:02X}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// A link's path with its `%XX` escapes decoded; `None` when they do not make UTF-8 text.
pub fn decode_link(link: &str) -> Option<String> {
    let bytes = link.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(hex) = link.get(i + 1..i + 3)
            && let Ok(byte) = u8::from_str_radix(hex, 16)
        {
            out.push(byte);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}
