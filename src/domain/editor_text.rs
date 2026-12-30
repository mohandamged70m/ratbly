//! Markdown-ish text helpers for the editor test (roadmap step 1).
//!
//! The document is stored as Markdown text. These helpers are pure so the
//! Arabic/English/mixed round-trip can be unit-tested without a GUI.

/// Escape text for embedding in HTML.
pub fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Render the small Markdown subset used by the editor test to HTML.
///
/// Supported: `#`/`##`/`###` headings, `- ` bullet lines, blank-line
/// separated paragraphs, `**bold**`, `*italic*`, and `` `code` `` inline.
/// Everything else is shown literally (HTML-escaped). Unicode text,
/// including Arabic, is passed through unchanged.
pub fn markdown_to_html(markdown: &str) -> String {
    let mut html = String::new();
    let mut in_list = false;

    let close_list = |html: &mut String, in_list: &mut bool| {
        if *in_list {
            html.push_str("</ul>\n");
            *in_list = false;
        }
    };

    for line in markdown.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            close_list(&mut html, &mut in_list);
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("- ") {
            if !in_list {
                html.push_str("<ul>\n");
                in_list = true;
            }
            html.push_str(&format!("<li dir=\"auto\">{}</li>\n", inline(rest)));
            continue;
        }
        close_list(&mut html, &mut in_list);
        if let Some(rest) = trimmed.strip_prefix("### ") {
            html.push_str(&format!("<h3 dir=\"auto\">{}</h3>\n", inline(rest)));
        } else if let Some(rest) = trimmed.strip_prefix("## ") {
            html.push_str(&format!("<h2 dir=\"auto\">{}</h2>\n", inline(rest)));
        } else if let Some(rest) = trimmed.strip_prefix("# ") {
            html.push_str(&format!("<h1 dir=\"auto\">{}</h1>\n", inline(rest)));
        } else {
            html.push_str(&format!("<p dir=\"auto\">{}</p>\n", inline(trimmed)));
        }
    }
    close_list(&mut html, &mut in_list);
    html
}

/// Apply inline `**bold**`, `*italic*`, and `` `code` `` to one line.
/// The input is escaped first, so markup in the text can never inject HTML.
fn inline(text: &str) -> String {
    let escaped = escape_html(text);
    let mut out = String::with_capacity(escaped.len());
    let mut rest = escaped.as_str();
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("**") {
            if let Some(end) = after.find("**") {
                out.push_str("<strong>");
                out.push_str(&after[..end]);
                out.push_str("</strong>");
                rest = &after[end + 2..];
                continue;
            }
        }
        if let Some(after) = rest.strip_prefix('`') {
            if let Some(end) = after.find('`') {
                out.push_str("<code>");
                out.push_str(&after[..end]);
                out.push_str("</code>");
                rest = &after[end + 1..];
                continue;
            }
        }
        if let Some(after) = rest.strip_prefix('*') {
            if let Some(end) = after.find('*') {
                if end > 0 {
                    out.push_str("<em>");
                    out.push_str(&after[..end]);
                    out.push_str("</em>");
                    rest = &after[end + 1..];
                    continue;
                }
            }
        }
        let ch = rest.chars().next().unwrap();
        out.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    out
}

/// Wrap the byte range `start..end` in `marker` (e.g. `**`).
/// Returns the new text and the byte range that should stay selected.
/// An empty selection wraps the whole text instead of doing nothing,
/// so a toolbar click always has a visible effect in the small test app.
pub fn wrap_range(text: &str, start: usize, end: usize, marker: &str) -> (String, usize, usize) {
    let (start, end) = if start == end {
        (0, text.len())
    } else {
        (start.min(text.len()), end.min(text.len()))
    };
    let start = floor_char_boundary(text, start);
    let end = floor_char_boundary(text, end).max(start);
    let m = marker.len();
    let mut out = String::with_capacity(text.len() + 2 * m);
    out.push_str(&text[..start]);
    out.push_str(marker);
    out.push_str(&text[start..end]);
    out.push_str(marker);
    out.push_str(&text[end..]);
    (out, start + m, end + m)
}

/// Prefix the line containing byte offset `pos` with `prefix` (e.g. `# `).
/// Returns the new text and the new cursor offset (kept on the same
/// character it was on).
pub fn prefix_line(text: &str, pos: usize, prefix: &str) -> (String, usize) {
    let pos = floor_char_boundary(text, pos.min(text.len()));
    let line_start = text[..pos].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_end = text[pos..]
        .find('\n')
        .map(|i| pos + i)
        .unwrap_or(text.len());
    let line = &text[line_start..line_end];
    if let Some(stripped) = line.strip_prefix(prefix) {
        // Toggle off.
        let mut out = String::with_capacity(text.len() - prefix.len());
        out.push_str(&text[..line_start]);
        out.push_str(stripped);
        out.push_str(&text[line_end..]);
        (out, pos - prefix.len())
    } else {
        let mut out = String::with_capacity(text.len() + prefix.len());
        out.push_str(&text[..line_start]);
        out.push_str(prefix);
        out.push_str(&text[line_start..]);
        (out, pos + prefix.len())
    }
}

fn floor_char_boundary(text: &str, mut idx: usize) -> usize {
    idx = idx.min(text.len());
    while idx > 0 && !text.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

#[cfg(test)]
mod tests {
    use super::*;

    // Typed examples for the step-1 done check: Arabic, English, and mixed
    // bidi text must survive formatting and rendering with no loss.
    const ARABIC: &str = "مرحبا بالعالم";
    const MIXED: &str = "Hello مرحبا world بالعالم 123";

    #[test]
    fn arabic_and_mixed_text_pass_through_unchanged() {
        assert_eq!(
            markdown_to_html(ARABIC),
            "<p dir=\"auto\">مرحبا بالعالم</p>\n"
        );
        assert_eq!(
            markdown_to_html(MIXED),
            "<p dir=\"auto\">Hello مرحبا world بالعالم 123</p>\n"
        );
    }

    #[test]
    fn headings_lists_and_inline_marks_render() {
        let md = "# Title\n\n- one\n- two\n\nSome **bold** and *italic* and `code`.";
        let html = markdown_to_html(md);
        assert!(html.contains("<h1 dir=\"auto\">Title</h1>"), "{html}");
        assert!(html.contains("<li dir=\"auto\">one</li>"), "{html}");
        assert!(html.contains("<li dir=\"auto\">two</li>"), "{html}");
        assert!(html.contains("<strong>bold</strong>"), "{html}");
        assert!(html.contains("<em>italic</em>"), "{html}");
        assert!(html.contains("<code>code</code>"), "{html}");
        assert!(html.contains("</ul>"), "{html}");
    }

    #[test]
    fn arabic_inside_marks_is_preserved() {
        let html = markdown_to_html("**مهم** جدا");
        assert!(html.contains("<strong>مهم</strong>"), "{html}");
    }

    #[test]
    fn html_in_text_is_escaped_not_injected() {
        let html = markdown_to_html("<script>alert(1)</script>");
        assert!(!html.contains("<script>"), "{html}");
        assert!(html.contains("&lt;script&gt;"), "{html}");
    }

    #[test]
    fn wrap_range_wraps_selection_and_keeps_it_selected() {
        let (out, start, end) = wrap_range("hello world", 6, 11, "**");
        assert_eq!(out, "hello **world**");
        assert_eq!(&out[start..end], "world");
    }

    #[test]
    fn wrap_range_with_empty_selection_wraps_everything() {
        let (out, start, end) = wrap_range("abc", 1, 1, "*");
        assert_eq!(out, "*abc*");
        assert_eq!(&out[start..end], "abc");
    }

    #[test]
    fn wrap_range_never_splits_a_char() {
        // Byte 1 is inside the first Arabic char (2 bytes each here:
        // م = 2 bytes). Rounding down must keep the text valid.
        let (out, _, _) = wrap_range(ARABIC, 1, 3, "**");
        assert!(out.starts_with("**"));
        assert_eq!(out.matches("**").count(), 2);
    }

    #[test]
    fn prefix_line_adds_and_toggles_heading() {
        let (out, pos) = prefix_line("one\ntwo", 5, "# ");
        assert_eq!(out, "one\n# two");
        assert_eq!(pos, 7);
        let (back, pos) = prefix_line(&out, pos, "# ");
        assert_eq!(back, "one\ntwo");
        assert_eq!(pos, 5);
    }

    #[test]
    fn round_trip_through_save_load_keeps_every_byte() {
        // The done check "saved, closed and reopened with no loss" at the
        // text layer: serialize -> deserialize is the identity on the
        // exact strings a user types, including bidi mixes.
        for text in [ARABIC, MIXED, "line1\n\n- مرحبا\n- hello", "**مهم**"] {
            let saved = serde_json::to_string(text).unwrap();
            let loaded: String = serde_json::from_str(&saved).unwrap();
            assert_eq!(loaded, text);
        }
    }
}
