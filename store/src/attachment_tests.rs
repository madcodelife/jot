//! Images saved for notes (`attachment.rs`): where they go, their names, the links to them, a locked note refusing
//! them, and the folder staying out of the notes.

use std::fs;
use std::sync::mpsc;
use std::time::Duration;

use crate::*;

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("Jot")).unwrap();
    (dir, store)
}

fn at(second: i8) -> DateTime {
    jiff::civil::date(2026, 11, 28).at(9, 15, second, 0)
}

fn attachments(store: &Store) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(store.root().join(ATTACHMENTS))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn an_image_is_saved_in_attachments_named_after_its_note_and_time() {
    let (_dir, store) = store();
    store.create("Groceries", "milk\n", Source::User).unwrap();
    let saved = store
        .save_attachment("groceries", b"\x89PNG", "png", at(3))
        .unwrap();
    assert_eq!(saved.name, "Groceries 2026-11-28 09.15.03.png");
    assert_eq!(
        saved.link,
        "attachments/Groceries%202026-11-28%2009.15.03.png"
    );
    let path = store.root().join(ATTACHMENTS).join(&saved.name);
    assert_eq!(fs::read(path).unwrap(), b"\x89PNG");
    // The note is left as it was: the editor puts the link in.
    assert_eq!(store.read("Groceries").unwrap().unwrap().body, "milk\n");
    // Read back by its link.
    assert_eq!(
        store.attachment(&saved.link).unwrap().as_deref(),
        Some(&b"\x89PNG"[..])
    );
}

#[test]
fn a_name_taken_is_numbered() {
    let (_dir, store) = store();
    store.create("Trip", "", Source::User).unwrap();
    let first = store.save_attachment("Trip", b"1", "PNG", at(0)).unwrap();
    let second = store.save_attachment("Trip", b"2", "png", at(0)).unwrap();
    let third = store.save_attachment("Trip", b"3", ".jpg", at(0)).unwrap();
    assert_eq!(first.name, "Trip 2026-11-28 09.15.00.png");
    assert_eq!(second.name, "Trip 2026-11-28 09.15.00 2.png");
    assert_eq!(third.name, "Trip 2026-11-28 09.15.00.jpg");
    // No temporary file is left behind.
    assert_eq!(
        attachments(&store),
        [
            "Trip 2026-11-28 09.15.00 2.png",
            "Trip 2026-11-28 09.15.00.jpg",
            "Trip 2026-11-28 09.15.00.png"
        ]
    );
    assert_eq!(
        store.attachment(&second.link).unwrap().as_deref(),
        Some(&b"2"[..])
    );
}

#[test]
fn links_encode_what_markdown_would_misread() {
    assert_eq!(encode_link("a b(1)%#?.png"), "a%20b%281%29%25%23%3F.png");
    assert_eq!(encode_link("会议 记录.png"), "会议%20记录.png");
    assert_eq!(
        decode_link("a%20b%281%29%25%23%3F.png").as_deref(),
        Some("a b(1)%#?.png")
    );
    assert_eq!(
        decode_link("%E4%BC%9A%E8%AE%AE.png").as_deref(),
        Some("会议.png")
    );
    assert_eq!(decode_link("%FF.png"), None);
    assert_eq!(decode_link("100%.png").as_deref(), Some("100%.png"));
}

#[test]
fn a_note_with_brackets_in_its_title_links_to_its_image() {
    let (_dir, store) = store();
    store.create("Plan (v2) #1", "", Source::User).unwrap();
    let saved = store
        .save_attachment("Plan (v2) #1", b"x", "png", at(1))
        .unwrap();
    assert_eq!(
        saved.link,
        "attachments/Plan%20%28v2%29%20%231%202026-11-28%2009.15.01.png"
    );
    assert_eq!(
        store.attachment(&saved.link).unwrap().as_deref(),
        Some(&b"x"[..])
    );
}

#[test]
fn a_locked_note_takes_no_image() {
    let (dir, store) = store();
    fs::write(
        store.root().join("Passport.md"),
        "---\nlocked: true\n---\nE123\n",
    )
    .unwrap();
    assert!(matches!(
        store.save_attachment("Passport", b"x", "png", at(0)),
        Err(StoreError::Locked)
    ));
    let source = dir.path().join("photo.png");
    fs::write(&source, b"x").unwrap();
    assert!(matches!(
        store.attach_file("Passport", &source, at(0)),
        Err(StoreError::Locked)
    ));
    assert!(!store.root().join(ATTACHMENTS).exists());
}

#[test]
fn a_missing_note_or_a_file_that_is_no_image_is_refused() {
    let (dir, store) = store();
    assert!(matches!(
        store.save_attachment("Nowhere", b"x", "png", at(0)),
        Err(StoreError::NotFound)
    ));
    store.create("Trip", "", Source::User).unwrap();
    assert!(matches!(
        store.save_attachment("Trip", b"x", "exe", at(0)),
        Err(StoreError::Io(error)) if error.kind() == std::io::ErrorKind::InvalidInput
    ));
    let source = dir.path().join("notes.txt");
    fs::write(&source, b"x").unwrap();
    assert!(matches!(
        store.attach_file("Trip", &source, at(0)),
        Err(StoreError::Io(error)) if error.kind() == std::io::ErrorKind::InvalidInput
    ));
}

#[test]
fn a_dropped_file_is_copied_keeping_its_extension() {
    let (dir, store) = store();
    store.create("Trip", "", Source::User).unwrap();
    let source = dir.path().join("Beach.JPEG");
    fs::write(&source, b"jpeg").unwrap();
    let saved = store.attach_file("Trip", &source, at(9)).unwrap();
    assert_eq!(saved.name, "Trip 2026-11-28 09.15.09.jpeg");
    assert_eq!(fs::read(&source).unwrap(), b"jpeg");
    assert_eq!(
        store.attachment(&saved.link).unwrap().as_deref(),
        Some(&b"jpeg"[..])
    );
}

#[test]
fn only_images_inside_the_notes_folder_are_read() {
    let (dir, store) = store();
    fs::write(dir.path().join("secret.png"), b"x").unwrap();
    fs::create_dir_all(store.root().join("images")).unwrap();
    fs::write(store.root().join("images").join("a b.png"), b"ok").unwrap();
    fs::write(store.root().join("Trip.md"), b"text").unwrap();
    // Other relative images of the folder show too (notes made in another editor).
    assert_eq!(
        store.attachment("images/a%20b.png").unwrap().as_deref(),
        Some(&b"ok"[..])
    );
    assert_eq!(
        store.attachment("./images/a b.png").unwrap().as_deref(),
        Some(&b"ok"[..])
    );
    for link in [
        "../secret.png",
        "images/../../secret.png",
        "%2E%2E/secret.png",
        "/etc/hosts.png",
        "file:///tmp/a.png",
        "https://example.com/a.png",
        "Trip.md",
        "attachments/missing.png",
    ] {
        assert_eq!(store.attachment(link).unwrap(), None, "{link}");
    }
}

#[test]
fn the_attachments_folder_is_no_note_and_wakes_no_watcher() {
    let (_dir, store) = store();
    store.create("Trip", "", Source::User).unwrap();
    store.save_attachment("Trip", b"x", "png", at(0)).unwrap();
    // A file named like a note inside it is not one either.
    fs::write(store.root().join(ATTACHMENTS).join("Inside.md"), "x").unwrap();
    let titles: Vec<String> = store.list().unwrap().into_iter().map(|m| m.title).collect();
    assert_eq!(titles, ["Trip"]);
    assert_eq!(store.search("Inside", 10).unwrap().len(), 0);
    assert!(store.read("attachments").unwrap().is_none());

    let (tx, rx) = mpsc::channel();
    let _watcher = store.watch(move || tx.send(()).unwrap()).unwrap();
    // Let the watcher start before anything changes.
    std::thread::sleep(Duration::from_millis(300));
    while rx.try_recv().is_ok() {}
    store.save_attachment("Trip", b"y", "png", at(1)).unwrap();
    fs::write(store.root().join(ATTACHMENTS).join("Other.md"), "x").unwrap();
    assert!(rx.recv_timeout(Duration::from_millis(800)).is_err());
}

#[test]
fn image_names() {
    for yes in [
        "a.png", "A.JPG", "x/y.jpeg", "s.heic", "s.webp", "s.gif", "s.tiff",
    ] {
        assert!(is_image_name(yes), "{yes}");
    }
    for no in ["a.md", "a", "png", "a.pdf", "a.png.txt", "a.svg"] {
        assert!(!is_image_name(no), "{no}");
    }
}

#[test]
fn moving_the_notes_takes_their_images_along() {
    let (dir, store) = store();
    store.create("Trip", "", Source::User).unwrap();
    let saved = store.save_attachment("Trip", b"sea", "png", at(0)).unwrap();
    let other = store.save_attachment("Trip", b"sky", "png", at(1)).unwrap();
    let same = store.save_attachment("Trip", b"sun", "png", at(2)).unwrap();
    let to = Store::open(dir.path().join("Cloud")).unwrap();
    fs::create_dir_all(to.root().join(ATTACHMENTS)).unwrap();
    // The other folder has a different file under one name, and the very same bytes under another.
    fs::write(to.root().join(ATTACHMENTS).join(&other.name), b"else").unwrap();
    fs::write(to.root().join(ATTACHMENTS).join(&same.name), b"sun").unwrap();
    let moved = store.move_into(&to).unwrap();
    assert_eq!(moved.moved, ["Trip"]);
    assert_eq!(
        moved
            .attachments_left
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        [other.name.as_str()]
    );
    assert_eq!(
        to.attachment(&saved.link).unwrap().as_deref(),
        Some(&b"sea"[..])
    );
    assert_eq!(
        to.attachment(&same.link).unwrap().as_deref(),
        Some(&b"sun"[..])
    );
    assert_eq!(
        to.attachment(&other.link).unwrap().as_deref(),
        Some(&b"else"[..])
    );
    // Left here: the one whose name was taken.
    assert_eq!(attachments(&store), std::slice::from_ref(&other.name));
}

/// The start of a PNG `width` by `height` pixels: its signature and header chunk.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    bytes
}

/// The start of a JPEG `width` by `height` pixels, with an EXIF orientation (`None`: no EXIF) in either byte order.
fn jpeg(width: u16, height: u16, orientation: Option<u16>, little: bool) -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xD8];
    if let Some(orientation) = orientation {
        let u16b = |v: u16| {
            if little {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            }
        };
        let u32b = |v: u32| {
            if little {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            }
        };
        let mut tiff: Vec<u8> = if little {
            b"II*\0".to_vec()
        } else {
            b"MM\0*".to_vec()
        };
        tiff.extend(u32b(8));
        // One directory entry: a SHORT, count 1, the orientation.
        tiff.extend(u16b(1));
        tiff.extend(u16b(0x0112));
        tiff.extend(u16b(3));
        tiff.extend(u32b(1));
        tiff.extend(u16b(orientation));
        tiff.extend([0, 0]);
        tiff.extend(u32b(0));
        let mut segment = b"Exif\0\0".to_vec();
        segment.extend(tiff);
        bytes.extend([0xFF, 0xE1]);
        bytes.extend(((segment.len() + 2) as u16).to_be_bytes());
        bytes.extend(segment);
    }
    // A baseline frame: precision, height, width, one component.
    bytes.extend([0xFF, 0xC0, 0, 11, 8]);
    bytes.extend(height.to_be_bytes());
    bytes.extend(width.to_be_bytes());
    bytes.extend([1, 1, 0x11, 0]);
    bytes.extend([0xFF, 0xDA, 0, 8, 1, 1, 0, 0, 0x3F, 0]);
    bytes
}

#[test]
fn an_images_size_comes_from_its_header() {
    assert_eq!(image_size(&png(640, 480)), Some((640, 480)));
    assert_eq!(image_size(&png(1, 3000)), Some((1, 3000)));
    assert_eq!(
        image_size(&jpeg(4032, 3024, None, false)),
        Some((4032, 3024))
    );
    // GIF: the logical screen's size, little-endian.
    assert_eq!(
        image_size(b"GIF89a\x20\x03\x58\x02\0\0\0"),
        Some((800, 600))
    );
    // A BMP's header: its width and height after the file header.
    let mut bmp = b"BM".to_vec();
    bmp.extend([0; 12]);
    bmp.extend(40u32.to_le_bytes());
    bmp.extend(120i32.to_le_bytes());
    bmp.extend(90i32.to_le_bytes());
    bmp.extend([1, 0, 24, 0]);
    assert_eq!(image_size(&bmp), Some((120, 90)));
    for nothing in [&b""[..], b"\x89PNG", b"not an image at all", &png(0, 10)] {
        assert_eq!(image_size(nothing), None, "{nothing:?}");
    }
}

#[test]
fn a_turned_photo_has_its_sides_swapped() {
    for little in [false, true] {
        // 6 and 8: a quarter turn, as a phone held upright takes it; 5 and 7 mirrored too.
        for orientation in 5..=8 {
            assert_eq!(
                image_size(&jpeg(4032, 3024, Some(orientation), little)),
                Some((3024, 4032)),
                "{orientation} {little}"
            );
        }
        for orientation in 1..=4 {
            assert_eq!(
                image_size(&jpeg(4032, 3024, Some(orientation), little)),
                Some((4032, 3024)),
                "{orientation} {little}"
            );
        }
    }
}
