//! `Capture`: the text selected in the app in front, which the capture
//! shortcut (Settings › Summon & Shortcuts, off by default) files in the
//! inbox note, and the inbox entry it becomes.
//!
//! Reading the selection is the platform's
//! ([`platform::selected_text`](crate::platform)): on macOS the focused
//! element's selected text through the Accessibility API, else a copy
//! (⌘C) read from the pasteboard, which is put back as it was. The entry's
//! form is here, the same on every platform ([`entry`]).

use nsh_core::prelude::*;

use crate::platform;

/// The text selected in the app in front.
#[module]
pub struct Capture;

#[module]
impl Capture {
    /// The text selected in the app in front, and that app's name (`null`
    /// for Jot itself); `null` when nothing is selected, or where the
    /// platform cannot read it (no Accessibility permission, not macOS).
    /// Reading may wait on the app (at most about a second), so it runs off
    /// the engine thread.
    pub async fn selection() -> Option<CapturedText> {
        blocking(platform::selected_text)
            .await
            .ok()
            .flatten()
            .map(|selected| CapturedText {
                text: selected.text,
                app: selected.app,
            })
    }

    /// The inbox entry `text` becomes: a line of the time it was captured
    /// (`time`, `"HH:mm"`) and where from (`from`, "from Safari", in the
    /// language shown), as the inbox's lines start, with the text quoted
    /// under it. `null` when `text` is blank.
    pub fn entry(text: String, time: String, from: Option<String>) -> Option<String> {
        entry(&text, &time, from.as_deref())
    }
}

/// The selected text and the app it was selected in.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct CapturedText {
    /// As the app gave it.
    pub text: String,
    /// The app's name ("Safari"); `null` when it is Jot itself or has none.
    pub app: Option<String>,
}

/// What the platform read: the selected text, and the app's name.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) struct Selected {
    pub text: String,
    pub app: Option<String>,
}

/// The inbox entry of captured `text`: `- 14:30 from Safari`, then each of its lines quoted (`  > …`), indented
/// under the line, so the entry stays one item of the inbox's list. Line breaks of any platform become `\n`; spaces
/// at the ends of lines, blank lines at the start and end, and all but one of blank lines in a row go. `None` for
/// text with nothing but white space.
pub(crate) fn entry(text: &str, time: &str, from: Option<&str>) -> Option<String> {
    let text = text
        .replace("\r\n", "\n")
        .replace(['\r', '\u{2028}', '\u{2029}'], "\n");
    let mut quoted: Vec<&str> = Vec::new();
    for line in text.split('\n').map(str::trim_end) {
        if line.trim().is_empty() && quoted.last().is_none_or(|last| last.is_empty()) {
            continue;
        }
        quoted.push(if line.trim().is_empty() { "" } else { line });
    }
    while quoted.last().is_some_and(|last| last.is_empty()) {
        quoted.pop();
    }
    if quoted.is_empty() {
        return None;
    }
    let mut out = format!("- {time}");
    if let Some(from) = from.map(str::trim).filter(|from| !from.is_empty()) {
        out.push(' ');
        out.push_str(from);
    }
    for line in quoted {
        out.push_str(if line.is_empty() { "\n  >" } else { "\n  > " });
        out.push_str(line);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::entry;

    #[test]
    fn a_line_is_quoted_under_the_time_and_the_app() {
        assert_eq!(
            entry("Ship it on Friday", "14:30", Some("from Safari")).as_deref(),
            Some("- 14:30 from Safari\n  > Ship it on Friday")
        );
        assert_eq!(
            entry("周五发布", "09:05", Some("来自 备忘录")).as_deref(),
            Some("- 09:05 来自 备忘录\n  > 周五发布")
        );
    }

    #[test]
    fn without_an_app_the_time_alone_heads_it() {
        assert_eq!(entry("a", "08:00", None).as_deref(), Some("- 08:00\n  > a"));
        assert_eq!(
            entry("a", "08:00", Some("  ")).as_deref(),
            Some("- 08:00\n  > a")
        );
    }

    #[test]
    fn lines_keep_their_indent_and_lose_their_trailing_spaces() {
        assert_eq!(
            entry("fn main() {  \n    run();\n}\t", "10:00", Some("from Zed")).as_deref(),
            Some("- 10:00 from Zed\n  > fn main() {\n  >     run();\n  > }")
        );
    }

    #[test]
    fn blank_lines_inside_stay_one_and_at_the_ends_go() {
        assert_eq!(
            entry("\n\n  \none\n\n\n\ntwo\n \n", "10:00", None).as_deref(),
            Some("- 10:00\n  > one\n  >\n  > two")
        );
    }

    #[test]
    fn every_line_break_is_one() {
        assert_eq!(
            entry("a\r\nb\rc\u{2028}d", "10:00", None).as_deref(),
            Some("- 10:00\n  > a\n  > b\n  > c\n  > d")
        );
    }

    #[test]
    fn quote_marks_and_list_marks_in_the_text_stay_text() {
        assert_eq!(
            entry("> said\n- [ ] not a to-do", "10:00", None).as_deref(),
            Some("- 10:00\n  > > said\n  > - [ ] not a to-do")
        );
    }

    #[test]
    fn blank_text_is_no_entry() {
        assert_eq!(entry("", "10:00", None), None);
        assert_eq!(entry(" \n\t\r\n ", "10:00", Some("from Safari")), None);
    }
}
