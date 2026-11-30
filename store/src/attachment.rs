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

/// An image's size as it shows, in pixels (width, height), read from its file's header (`bytes`, the whole file or its
/// start): PNG, JPEG, GIF, WebP, HEIC, TIFF and BMP. A photo turned by its EXIF orientation (JPEG, TIFF) or by HEIC's
/// rotation has its sides swapped, as it is drawn. `None` when the header says no size (not an image of those, cut
/// short, a side of 0).
pub fn image_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let size = imagesize::blob_size(bytes).ok()?;
    let (width, height) = (
        u32::try_from(size.width).ok()?,
        u32::try_from(size.height).ok()?,
    );
    if width == 0 || height == 0 {
        return None;
    }
    // EXIF orientations 5 to 8 turn the picture a quarter: its sides swap.
    let turned = match imagesize::image_type(bytes).ok()? {
        imagesize::ImageType::Jpeg => jpeg_exif(bytes).and_then(exif_orientation),
        imagesize::ImageType::Tiff => exif_orientation(bytes),
        _ => None,
    }
    .is_some_and(|orientation| (5..=8).contains(&orientation));
    Some(if turned {
        (height, width)
    } else {
        (width, height)
    })
}

/// The TIFF structure of a JPEG's EXIF segment (APP1, `Exif\0\0`), if it has one before its image data.
fn jpeg_exif(bytes: &[u8]) -> Option<&[u8]> {
    let mut at = 2;
    while at + 4 <= bytes.len() {
        if bytes[at] != 0xFF {
            return None;
        }
        let marker = bytes[at + 1];
        // Start of scan: the image data, past the metadata.
        if marker == 0xDA {
            return None;
        }
        let length = u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]) as usize;
        let segment = bytes.get(at + 4..at + 2 + length)?;
        if marker == 0xE1
            && let Some(tiff) = segment.strip_prefix(b"Exif\0\0")
        {
            return Some(tiff);
        }
        at += 2 + length;
    }
    None
}

/// The orientation (1 to 8) a TIFF structure's first directory gives (tag 0x0112), if any.
fn exif_orientation(tiff: &[u8]) -> Option<u16> {
    let little = match tiff.get(..4)? {
        b"II*\0" => true,
        b"MM\0*" => false,
        _ => return None,
    };
    let u16_at = |at: usize| -> Option<u16> {
        let b: [u8; 2] = tiff.get(at..at + 2)?.try_into().ok()?;
        Some(if little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    };
    let u32_at = |at: usize| -> Option<u32> {
        let b: [u8; 4] = tiff.get(at..at + 4)?.try_into().ok()?;
        Some(if little {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    };
    let directory = u32_at(4)? as usize;
    let entries = u16_at(directory)? as usize;
    (0..entries)
        .map(|i| directory + 2 + i * 12)
        .find(|&entry| u16_at(entry) == Some(0x0112))
        .and_then(|entry| u16_at(entry + 8))
        .filter(|orientation| (1..=8).contains(orientation))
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
