use std::fs;
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

use super::*;

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("Jot")).unwrap();
    (dir, store)
}

/// Sets a note's mtime, so ordering tests do not depend on the clock's resolution.
fn touch(store: &Store, title: &str, seconds: u64) {
    let file = fs::File::options()
        .write(true)
        .open(store.root().join(format!("{title}.md")))
        .unwrap();
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
        .unwrap();
}

fn file_names(store: &Store) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(store.root())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn titles(notes: &[NoteMeta]) -> Vec<&str> {
    notes.iter().map(|meta| meta.title.as_str()).collect()
}

#[test]
fn open_creates_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("a").join("b");
    let store = Store::open(&root).unwrap();
    assert!(root.is_dir());
    assert_eq!(store.root(), root);
    assert!(store.list().unwrap().is_empty());
}

#[test]
fn titles_are_cleaned() {
    let (_dir, store) = store();
    let meta = store.create("  a/b\\c:d\te  ", "x", Source::User).unwrap();
    assert_eq!(meta.title, "a-b-c-d-e");
    assert!(store.root().join("a-b-c-d-e.md").is_file());
    // Lookups clean the same way.
    assert_eq!(store.read("a/b\\c:d\te").unwrap().unwrap().body, "x");
}

#[test]
fn bad_titles_are_rejected() {
    let (_dir, store) = store();
    for title in ["", "   ", ".", "..", ".hidden", "  .x", &"x".repeat(300)] {
        assert!(
            matches!(
                store.create(title, "", Source::User),
                Err(StoreError::InvalidTitle)
            ),
            "{title:?}"
        );
    }
    assert!(matches!(store.read(""), Err(StoreError::InvalidTitle)));
    assert!(file_names(&store).is_empty());
}

#[test]
fn create_and_read() {
    let (_dir, store) = store();
    let meta = store
        .create("Wifi", "password: hunter2\n", Source::User)
        .unwrap();
    assert_eq!(meta.source, Source::User);
    assert_eq!(meta.preview, "password: hunter2");
    assert_eq!(
        fs::read_to_string(store.root().join("Wifi.md")).unwrap(),
        "password: hunter2\n"
    );
    let note = store.read("Wifi").unwrap().unwrap();
    assert_eq!(note.body, "password: hunter2\n");
    assert_eq!(note.meta, meta);
    assert!(store.read("Missing").unwrap().is_none());
}

#[test]
fn claude_notes_get_frontmatter() {
    let (_dir, store) = store();
    let meta = store
        .create("Command", "ls -la", Source::agent("claude"))
        .unwrap();
    assert_eq!(meta.source, Source::agent("claude"));
    assert_eq!(
        fs::read_to_string(store.root().join("Command.md")).unwrap(),
        "---\nsource: claude\n---\nls -la"
    );
    let note = store.read("Command").unwrap().unwrap();
    assert_eq!(note.body, "ls -la");
    assert_eq!(note.meta.preview, "ls -la");
}

#[test]
fn create_fails_on_an_existing_title_in_any_case() {
    let (_dir, store) = store();
    store.create("Groceries", "milk", Source::User).unwrap();
    for title in ["Groceries", "groceries", "GROCERIES", " Groceries "] {
        assert!(
            matches!(
                store.create(title, "eggs", Source::agent("claude")),
                Err(StoreError::AlreadyExists)
            ),
            "{title:?}"
        );
    }
    assert_eq!(store.read("groceries").unwrap().unwrap().body, "milk");
    assert_eq!(
        store.read("groceries").unwrap().unwrap().meta.title,
        "Groceries"
    );
}

#[test]
fn unknown_frontmatter_is_kept_on_every_write() {
    let (_dir, store) = store();
    let header = "---\nsource: claude\ntags: [a, b]\nx-custom: \"keep me\"\n---\n";
    fs::write(store.root().join("Meta.md"), format!("{header}first")).unwrap();

    let note = store.read("Meta").unwrap().unwrap();
    assert_eq!(note.body, "first");
    assert_eq!(note.meta.source, Source::agent("claude"));

    store.write("Meta", "second").unwrap();
    assert_eq!(
        fs::read_to_string(store.root().join("Meta.md")).unwrap(),
        format!("{header}second")
    );

    store.append("Meta", "third").unwrap();
    assert_eq!(
        fs::read_to_string(store.root().join("Meta.md")).unwrap(),
        format!("{header}second\n\nthird\n")
    );

    store.rename("Meta", "Renamed").unwrap();
    assert_eq!(
        fs::read_to_string(store.root().join("Renamed.md")).unwrap(),
        format!("{header}second\n\nthird\n")
    );
}

#[test]
fn frontmatter_edge_cases() {
    let (_dir, store) = store();
    // CRLF lines and a quoted value.
    fs::write(
        store.root().join("Crlf.md"),
        "---\r\nsource: \"Claude\"\r\n---\r\nbody\r\n",
    )
    .unwrap();
    let note = store.read("Crlf").unwrap().unwrap();
    assert_eq!(note.meta.source, Source::agent("claude"));
    assert_eq!(note.body, "body\r\n");
    store.write("Crlf", "new").unwrap();
    assert_eq!(
        fs::read_to_string(store.root().join("Crlf.md")).unwrap(),
        "---\r\nsource: \"Claude\"\r\n---\r\nnew"
    );

    // A web clipper's or a reading note's `source` is the user's, as is one in a nested map.
    for (name, frontmatter) in [
        ("Clip", "source: \"https://example.com/a\""),
        ("Book", "source: 某本书 # 第三章"),
        ("Nested", "meta:\n  source: claude"),
    ] {
        fs::write(
            store.root().join(format!("{name}.md")),
            format!("---\n{frontmatter}\n---\nbody"),
        )
        .unwrap();
        assert_eq!(
            store.read(name).unwrap().unwrap().meta.source,
            Source::User,
            "{name}"
        );
    }

    // A closing line at the end of the file.
    fs::write(store.root().join("Bare.md"), "---\nk: v\n---").unwrap();
    assert_eq!(store.read("Bare").unwrap().unwrap().body, "");
    store.write("Bare", "text").unwrap();
    assert_eq!(
        fs::read_to_string(store.root().join("Bare.md")).unwrap(),
        "---\nk: v\n---\ntext"
    );

    // No closing line: it is all body.
    fs::write(store.root().join("Open.md"), "---\nnot frontmatter").unwrap();
    let note = store.read("Open").unwrap().unwrap();
    assert_eq!(note.body, "---\nnot frontmatter");
    assert_eq!(note.meta.source, Source::User);

    // A rule later in the text is not frontmatter.
    fs::write(
        store.root().join("Rule.md"),
        "intro\n---\nsource: claude\n---\n",
    )
    .unwrap();
    let note = store.read("Rule").unwrap().unwrap();
    assert_eq!(note.meta.source, Source::User);
    assert_eq!(note.body, "intro\n---\nsource: claude\n---\n");
}

#[test]
fn write_replaces_the_body_or_creates_a_user_note() {
    let (_dir, store) = store();
    let meta = store.write("Draft", "one").unwrap();
    assert_eq!(meta.source, Source::User);
    assert_eq!(
        fs::read_to_string(store.root().join("Draft.md")).unwrap(),
        "one"
    );

    // Another case writes to the same note.
    let meta = store.write("draft", "two").unwrap();
    assert_eq!(meta.title, "Draft");
    assert_eq!(file_names(&store), ["Draft.md"]);
    assert_eq!(store.read("Draft").unwrap().unwrap().body, "two");
}

#[test]
fn append_adds_a_paragraph() {
    let (_dir, store) = store();
    assert!(matches!(
        store.append("Log", "x"),
        Err(StoreError::NotFound)
    ));

    store.create("Log", "first\n\n\n", Source::User).unwrap();
    store.append("log", "second").unwrap();
    store.append("Log", "third\n").unwrap();
    assert_eq!(
        store.read("Log").unwrap().unwrap().body,
        "first\n\nsecond\n\nthird\n"
    );

    store.create("Empty", "", Source::User).unwrap();
    store.append("Empty", "only").unwrap();
    assert_eq!(store.read("Empty").unwrap().unwrap().body, "only\n");
}

#[test]
fn edit_replaces_the_one_place_of_a_text() {
    let (_dir, store) = store();
    assert!(matches!(
        store.edit("Hosts", "a", "b"),
        Err(StoreError::NotFound)
    ));
    let path = store.root().join("Hosts.md");
    fs::write(&path, "---\nip: 10.0.0.1\n---\nnas 10.0.0.1\npi 10.0.0.2\n").unwrap();

    // Once in the body: replaced there; the frontmatter (which holds it too) is never looked at.
    let edited = store.edit("hosts", "10.0.0.1", "10.0.0.9").unwrap();
    assert!(matches!(&edited, Edited::Done(meta) if meta.title == "Hosts"));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "---\nip: 10.0.0.1\n---\nnas 10.0.0.9\npi 10.0.0.2\n"
    );

    // None, or more than once (overlapping places counted): nothing changes.
    let before = fs::read_to_string(&path).unwrap();
    assert_eq!(store.edit("Hosts", "ip:", "x").unwrap(), Edited::Matches(0));
    assert_eq!(
        store.edit("Hosts", "10.0.0", "x").unwrap(),
        Edited::Matches(2)
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    // "haha" is in "hahaha" at two places that overlap.
    fs::write(store.root().join("Laugh.md"), "hahaha\n").unwrap();
    assert_eq!(
        store.edit("Laugh", "haha", "x").unwrap(),
        Edited::Matches(2)
    );
    assert_eq!(
        fs::read_to_string(store.root().join("Laugh.md")).unwrap(),
        "hahaha\n"
    );

    // Empty new text removes it; text across lines and in any script is matched as written.
    store.edit("Hosts", "\npi 10.0.0.2", "").unwrap();
    store.edit("Hosts", "nas", "群晖 NAS").unwrap();
    store
        .edit(
            "Hosts",
            "群晖 NAS 10.0.0.9\n",
            "群晖 NAS 10.0.0.9\n\n备注：静态 IP\n",
        )
        .unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "---\nip: 10.0.0.1\n---\n群晖 NAS 10.0.0.9\n\n备注：静态 IP\n"
    );

    // No text to look for, or a body that would become frontmatter: refused, nothing written.
    assert!(matches!(
        store.edit("Hosts", "", "x"),
        Err(StoreError::Io(error)) if error.kind() == io::ErrorKind::InvalidInput
    ));
    fs::write(store.root().join("Plain.md"), "rule\ntext\n---\nmore\n").unwrap();
    assert!(matches!(
        store.edit("Plain", "rule", "---"),
        Err(StoreError::Io(error)) if error.kind() == io::ErrorKind::InvalidInput
    ));
    assert_eq!(
        fs::read_to_string(store.root().join("Plain.md")).unwrap(),
        "rule\ntext\n---\nmore\n"
    );
}

#[test]
fn rename_moves_the_file() {
    let (_dir, store) = store();
    store.create("Old", "text", Source::User).unwrap();
    store.create("Taken", "other", Source::User).unwrap();

    assert!(matches!(
        store.rename("Missing", "X"),
        Err(StoreError::NotFound)
    ));
    assert!(matches!(
        store.rename("Old", "taken"),
        Err(StoreError::AlreadyExists)
    ));
    assert!(matches!(
        store.rename("Old", ".x"),
        Err(StoreError::InvalidTitle)
    ));

    let meta = store.rename("old", "New: name").unwrap();
    assert_eq!(meta.title, "New- name");
    assert_eq!(file_names(&store), ["New- name.md", "Taken.md"]);
    assert_eq!(store.read("New- name").unwrap().unwrap().body, "text");

    // Changing only the case is allowed.
    let meta = store.rename("New- name", "NEW- NAME").unwrap();
    assert_eq!(meta.title, "NEW- NAME");
    assert_eq!(file_names(&store), ["NEW- NAME.md", "Taken.md"]);
}

#[test]
fn delete_removes_the_file() {
    let (_dir, store) = store();
    store.create("Gone", "", Source::User).unwrap();
    store.delete("gone").unwrap();
    assert!(file_names(&store).is_empty());
    assert!(matches!(store.delete("Gone"), Err(StoreError::NotFound)));
}

#[test]
fn path_names_the_notes_file() {
    let (_dir, store) = store();
    store.create("Plan", "", Source::User).unwrap();
    assert_eq!(
        store.path("plan").unwrap(),
        Some(store.root().join("Plan.md"))
    );
    assert_eq!(store.path("Other").unwrap(), None);
    assert!(matches!(store.path(""), Err(StoreError::InvalidTitle)));
}

/// A note rebuilt from its text (the trash emptied, or a platform that does not say where the file went) keeps
/// its frontmatter, body and place in the list, and never replaces a note that took its title.
#[test]
fn restore_rebuilds_a_note_from_its_text() {
    let (_dir, store) = store();
    let modified = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let trashed = Trashed {
        title: "Kept".to_owned(),
        in_trash: Some(store.root().join("no-such-trash").join("Kept.md")),
        content: "---\nsource: claude\ncolor: red\n---\nThe body\n".to_owned(),
        modified,
    };
    let meta = store.restore(&trashed).unwrap();
    assert_eq!(meta.title, "Kept");
    assert_eq!(meta.source, Source::agent("claude"));
    assert_eq!(meta.modified, modified);
    assert_eq!(
        fs::read_to_string(store.root().join("Kept.md")).unwrap(),
        trashed.content
    );

    // Its title is taken now (in any case).
    assert!(matches!(
        store.restore(&Trashed {
            title: "KEPT".to_owned(),
            ..trashed.clone()
        }),
        Err(StoreError::AlreadyExists)
    ));
    assert_eq!(file_names(&store), ["Kept.md"]);
}

#[test]
fn trash_fails_for_a_missing_note() {
    let (_dir, store) = store();
    assert!(matches!(store.trash("Nothing"), Err(StoreError::NotFound)));
}

/// The real trash: the note goes there and comes back as the same file. The test takes back what it put in the
/// trash, so running it leaves nothing there.
#[cfg(target_os = "macos")]
#[test]
fn trash_moves_a_note_to_the_trash_and_restore_brings_it_back() {
    let (_dir, store) = store();
    store
        .create("Passport", "Expires in May", Source::agent("claude"))
        .unwrap();
    touch(&store, "Passport", 1_700_000_000);

    let trashed = store.trash("passport").unwrap();
    assert_eq!(trashed.title, "Passport");
    assert!(file_names(&store).is_empty());
    let in_trash = trashed.in_trash.clone().expect("the trash says where");
    assert!(in_trash.exists(), "{in_trash:?}");
    assert_eq!(trashed.content, "---\nsource: claude\n---\nExpires in May");

    // A note that took the title keeps it; the trashed one stays in the trash.
    store.create("Passport", "new", Source::User).unwrap();
    assert!(matches!(
        store.restore(&trashed),
        Err(StoreError::AlreadyExists)
    ));
    assert!(in_trash.exists());
    store.delete("Passport").unwrap();

    let meta = store.restore(&trashed).unwrap();
    assert!(!in_trash.exists(), "moved back out of the trash");
    assert_eq!(meta.title, "Passport");
    assert_eq!(meta.source, Source::agent("claude"));
    assert_eq!(
        meta.modified,
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)
    );
    assert_eq!(
        store.read("Passport").unwrap().unwrap().body,
        "Expires in May"
    );

    // Emptied from the trash meanwhile: rebuilt from its text.
    let trashed = store.trash("Passport").unwrap();
    fs::remove_file(trashed.in_trash.as_ref().unwrap()).unwrap();
    let meta = store.restore(&trashed).unwrap();
    assert_eq!(meta.source, Source::agent("claude"));
    assert_eq!(
        store.read("Passport").unwrap().unwrap().body,
        "Expires in May"
    );
}

#[test]
fn list_ignores_other_files_and_sorts_newest_first() {
    let (_dir, store) = store();
    store.create("A", "a", Source::User).unwrap();
    store.create("B", "b", Source::agent("claude")).unwrap();
    store.create("C", "c", Source::User).unwrap();
    touch(&store, "A", 200);
    touch(&store, "B", 300);
    touch(&store, "C", 100);
    fs::write(store.root().join("notes.txt"), "").unwrap();
    fs::write(store.root().join(".hidden.md"), "").unwrap();
    fs::write(store.root().join(".jot-x.tmp"), "").unwrap();
    fs::create_dir(store.root().join("Folder.md")).unwrap();

    let notes = store.list().unwrap();
    assert_eq!(titles(&notes), ["B", "A", "C"]);
    assert_eq!(notes[0].source, Source::agent("claude"));
    assert_eq!(
        notes[1].modified,
        SystemTime::UNIX_EPOCH + Duration::from_secs(200)
    );
}

#[test]
fn previews_are_one_short_line() {
    let (_dir, store) = store();
    let body = format!("# Title\n\n  {}\nend", "word ".repeat(100));
    let meta = store.create("Long", &body, Source::User).unwrap();
    assert!(!meta.preview.contains('\n'));
    assert!(meta.preview.starts_with("# Title word word"));
    assert!(meta.preview.ends_with('…'));
    assert!(meta.preview.chars().count() <= PREVIEW_CHARS + 1);

    let meta = store
        .create("Wide", &"字".repeat(500), Source::User)
        .unwrap();
    assert_eq!(meta.preview.chars().count(), PREVIEW_CHARS + 1);
}

#[test]
fn search_matches_every_term_in_title_or_body() {
    let (_dir, store) = store();
    store
        .create("Wifi", "Password: hunter2", Source::User)
        .unwrap();
    store
        .create("Router", "The wifi password is on the box", Source::User)
        .unwrap();
    store
        .create("Wifi password", "see Wifi", Source::User)
        .unwrap();
    store
        .create("Groceries", "milk, eggs", Source::User)
        .unwrap();
    touch(&store, "Wifi", 100);
    touch(&store, "Router", 300);
    touch(&store, "Wifi password", 50);
    touch(&store, "Groceries", 400);

    let hits = store.search("WIFI  password", 10).unwrap();
    let found: Vec<(&str, bool)> = hits
        .iter()
        .map(|hit| (hit.meta.title.as_str(), hit.title_match))
        .collect();
    // The title match first, then newest first.
    assert_eq!(
        found,
        [("Wifi password", true), ("Router", false), ("Wifi", false)]
    );
    assert_eq!(hits[1].snippet, "The wifi password is on the box");

    assert_eq!(store.search("wifi", 1).unwrap().len(), 1);
    assert!(store.search("wifi", 0).unwrap().is_empty());
    assert!(store.search("nothing", 10).unwrap().is_empty());

    // An empty query lists.
    let hits = store.search("  ", 2).unwrap();
    let found: Vec<&str> = hits.iter().map(|hit| hit.meta.title.as_str()).collect();
    assert_eq!(found, ["Groceries", "Router"]);
    assert_eq!(hits[0].snippet, "milk, eggs");
}

#[test]
fn search_snippets_show_the_first_match() {
    let (_dir, store) = store();
    let body = format!(
        "{}the needle is here\nand {}",
        "lorem ipsum ".repeat(30),
        "more text ".repeat(30)
    );
    store.create("Haystack", &body, Source::User).unwrap();
    let hit = &store.search("NEEDLE", 10).unwrap()[0];
    assert!(!hit.title_match);
    assert!(hit.snippet.starts_with('…'), "{}", hit.snippet);
    assert!(
        hit.snippet.contains("the needle is here and more"),
        "{}",
        hit.snippet
    );
    assert!(!hit.snippet.contains('\n'));
    assert!(hit.snippet.chars().count() <= PREVIEW_CHARS + 2);
    // Starts at a word.
    assert!(
        hit.snippet.starts_with("…lorem") || hit.snippet.starts_with("…ipsum"),
        "{}",
        hit.snippet
    );

    // A title-only match shows the preview.
    store.create("Needle", "short body", Source::User).unwrap();
    let hit = &store.search("needle", 10).unwrap()[0];
    assert_eq!(hit.meta.title, "Needle");
    assert_eq!(hit.snippet, "short body");

    // Lowercasing that changes lengths keeps offsets on the original text.
    store
        .create("Unicode", "İİİ café ÉCOLE", Source::User)
        .unwrap();
    let hit = &store.search("école", 10).unwrap()[0];
    assert_eq!(hit.snippet, "İİİ café ÉCOLE");
}

#[test]
fn search_matches_chinese_titles_by_pinyin() {
    let (_dir, store) = store();
    store
        .create("Ubuntu 服务器", "ssh root@10.0.0.2", Source::User)
        .unwrap();
    store.create("银行卡", "尾号 1234", Source::User).unwrap();
    store
        .create("Notes", "服务器 is down; fwq", Source::User)
        .unwrap();

    let titles = |query: &str| -> Vec<String> {
        store
            .search(query, 10)
            .unwrap()
            .into_iter()
            .map(|hit| hit.meta.title)
            .collect()
    };
    // Full pinyin, syllables as separate terms, starts of syllables, initials, a mixed query.
    for query in ["fuwuqi", "fu wu qi", "fuwu", "FWQ", "ubuntu fwq"] {
        assert!(
            titles(query).contains(&"Ubuntu 服务器".to_owned()),
            "{query}"
        );
    }
    // A heteronym's other reading (行: xing, hang).
    assert_eq!(titles("yinhang"), ["银行卡"]);
    assert_eq!(titles("yhk"), ["银行卡"]);
    // Bodies match by their text only: "fuwuqi" is not in the body of "Notes".
    assert_eq!(titles("fuwuqi"), ["Ubuntu 服务器"]);
    // A term by pinyin, another in the body.
    assert_eq!(titles("fwq root"), ["Ubuntu 服务器"]);
    assert!(titles("xyz").is_empty());

    let hit = &store.search("ubuntu fwq", 10).unwrap()[0];
    assert!(hit.pinyin_match && !hit.title_match);
    let hit = &store.search("ubuntu", 10).unwrap()[0];
    assert!(hit.title_match && !hit.pinyin_match);
}

#[test]
fn search_ranks_title_then_pinyin_then_body() {
    let (_dir, store) = store();
    store.create("服务器 fwq", "", Source::User).unwrap();
    store.create("服务器", "", Source::User).unwrap();
    store.create("旧服务器", "", Source::User).unwrap();
    store.create("Log", "fwq restarted", Source::User).unwrap();
    store
        .create("Older log", "fwq again", Source::User)
        .unwrap();
    touch(&store, "服务器 fwq", 100);
    touch(&store, "服务器", 300);
    touch(&store, "旧服务器", 200);
    touch(&store, "Log", 500);
    touch(&store, "Older log", 400);

    let hits = store.search("fwq", 10).unwrap();
    let found: Vec<(&str, bool, bool)> = hits
        .iter()
        .map(|hit| (hit.meta.title.as_str(), hit.title_match, hit.pinyin_match))
        .collect();
    // The title as written first, then by pinyin, then bodies; newest first within each.
    assert_eq!(
        found,
        [
            ("服务器 fwq", true, false),
            ("服务器", false, true),
            ("旧服务器", false, true),
            ("Log", false, false),
            ("Older log", false, false),
        ]
    );
}

/// How long pinyin search takes over 5000 notes with Chinese titles (prints it):
/// `cargo test -p jot-store --release pinyin_search_speed -- --ignored --nocapture`.
#[test]
#[ignore]
fn pinyin_search_speed() {
    let (_dir, store) = store();
    let words = [
        "服务器",
        "银行卡",
        "会议记录",
        "读书笔记",
        "旅行计划",
        "周报",
        "密码",
        "购物清单",
    ];
    for i in 0..5000 {
        let title = format!("{} {i}", words[i % words.len()]);
        store
            .create(&title, &format!("body {i} with some text"), Source::User)
            .unwrap();
    }
    // The pinyin part alone: every title read and matched, as a search does for a term not in it as written.
    let titles: Vec<String> = (0..5000)
        .map(|i| format!("{} {i}", words[i % words.len()]))
        .collect();
    let started = std::time::Instant::now();
    let matched = titles
        .iter()
        .filter(|title| hanzi::Readings::new(title).is_some_and(|r| r.matches("lvxingjh")))
        .count();
    println!(
        "pinyin alone: {matched} of 5000 titles in {:?}",
        started.elapsed()
    );
    for query in ["fwq", "lvxing jihua", "zzzz", "body"] {
        let started = std::time::Instant::now();
        let hits = store.search(query, 100).unwrap();
        println!("{query:?}: {} hits in {:?}", hits.len(), started.elapsed());
    }
}

#[test]
fn writes_are_atomic_and_leave_no_temporary_files() {
    let (_dir, store) = store();
    store
        .create("Note", "one", Source::agent("claude"))
        .unwrap();
    store.write("Note", "two").unwrap();
    store.append("Note", "three").unwrap();
    store.write("Other", "x").unwrap();
    assert_eq!(file_names(&store), ["Note.md", "Other.md"]);

    // The note is replaced by a rename, not rewritten in place: a handle to the old file still reads the old
    // text.
    let path = store.root().join("Note.md");
    let before = fs::read_to_string(&path).unwrap();
    let old = fs::File::open(&path).unwrap();
    store.write("Note", "four").unwrap();
    let mut old_text = String::new();
    std::io::Read::read_to_string(&mut &old, &mut old_text).unwrap();
    assert_eq!(old_text, before);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "---\nsource: claude\n---\nfour"
    );
}

#[cfg(unix)]
#[test]
fn writes_keep_permissions() {
    use std::os::unix::fs::PermissionsExt as _;
    let (_dir, store) = store();
    store.create("New", "", Source::User).unwrap();
    let path = store.root().join("New.md");
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o644
    );
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    store.write("New", "x").unwrap();
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn errors_display() {
    assert_eq!(StoreError::NotFound.to_string(), "note not found");
    let error = StoreError::from(io::Error::other("disk"));
    assert_eq!(error.to_string(), "disk");
    assert!(std::error::Error::source(&error).is_some());
}

#[test]
fn watch_reports_note_changes() {
    let (_dir, store) = store();
    let (sender, receiver) = mpsc::channel();
    let watcher = store
        .watch(move || {
            let _ = sender.send(());
        })
        .unwrap();
    // FSEvents may report the folder's creation late; let it settle.
    std::thread::sleep(Duration::from_millis(300));
    while receiver.try_recv().is_ok() {}

    store.create("Watched", "x", Source::User).unwrap();
    receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("a change after creating a note");

    drop(watcher);
}

#[test]
fn interrupted_calls_run_again() {
    let mut calls = 0;
    let result = retry(|| {
        calls += 1;
        if calls < 3 {
            Err(io::Error::from(io::ErrorKind::Interrupted))
        } else {
            Ok(calls)
        }
    });
    assert_eq!(result.unwrap(), 3);

    let mut calls = 0;
    let result: io::Result<()> = retry(|| {
        calls += 1;
        Err(io::Error::from(io::ErrorKind::Interrupted))
    });
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Interrupted);
    assert_eq!(calls, 17);
}

#[test]
fn remove_lines_takes_back_what_was_appended() {
    let (_dir, store) = store();
    store
        .create("Inbox", "- 09:00 first\n", Source::User)
        .unwrap();
    store
        .append("Inbox", "- 09:30 from Safari\n  > a\n  > b")
        .unwrap();
    assert_eq!(
        store.read("Inbox").unwrap().unwrap().body,
        "- 09:00 first\n\n- 09:30 from Safari\n  > a\n  > b\n"
    );
    // The blank line `append` put before it goes too.
    store
        .remove_lines("inbox", 2, "- 09:30 from Safari\n  > a\n  > b")
        .unwrap();
    assert_eq!(
        store.read("Inbox").unwrap().unwrap().body,
        "- 09:00 first\n"
    );

    // A line in the middle, with text after it: the blank line before it stays as the text's separator.
    store
        .create("Mid", "one\n\n- 10:00 two\n\nthree\n", Source::User)
        .unwrap();
    store.remove_lines("Mid", 2, "- 10:00 two").unwrap();
    assert_eq!(store.read("Mid").unwrap().unwrap().body, "one\n\nthree\n");

    // A to-do added right after another: only its own line goes.
    let todo = store
        .add_todo(Some("Mid"), "call", None, None, Source::User)
        .unwrap();
    let again = store
        .add_todo(Some("Mid"), "write", None, None, Source::User)
        .unwrap();
    assert_eq!(todo.line + 1, again.line);
    store
        .remove_lines("Mid", again.line, "- [ ] write")
        .unwrap();
    assert_eq!(
        store.read("Mid").unwrap().unwrap().body,
        "one\n\nthree\n\n- [ ] call\n"
    );

    // The only line of a note: the note is left empty.
    store.create("Solo", "only\n", Source::User).unwrap();
    store.remove_lines("Solo", 0, "only").unwrap();
    assert_eq!(store.read("Solo").unwrap().unwrap().body, "");
}

#[test]
fn remove_lines_refuses_lines_that_changed() {
    let (_dir, store) = store();
    store
        .create("Inbox", "- 09:00 first\n\n- 09:30 edited\n", Source::User)
        .unwrap();
    for (line, text) in [
        (2, "- 09:30 second"),
        (1, "- 09:30 edited"),
        (2, "- 09:30 edited\nmore"),
        (9, "- 09:30 edited"),
    ] {
        assert!(
            matches!(
                store.remove_lines("Inbox", line, text),
                Err(StoreError::Changed)
            ),
            "{line} {text:?}"
        );
    }
    assert_eq!(
        store.read("Inbox").unwrap().unwrap().body,
        "- 09:00 first\n\n- 09:30 edited\n"
    );
    assert!(matches!(
        store.remove_lines("Gone", 0, "x"),
        Err(StoreError::NotFound)
    ));
}
