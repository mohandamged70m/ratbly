//! The document editor component — the ONE replaceable editor boundary
//! from docs/04 ("Keep the editor behind one component so it can be
//! replaced").
//!
//! Step 1 finding: both named candidates are web/WASM editors. Their
//! DOM access (`web-sys` mounts) does not run inside a Dioxus Desktop
//! app, where Rust runs natively and only the markup runs in WebView2.
//! So this test component edits through a native `<textarea>` in the
//! webview (real IME composition, bidi cursor movement, and selection
//! come from WebView2 itself) with Markdown formatting applied by the
//! pure helpers in `domain::editor_text`. If a richer editor is ever
//! adopted, it replaces this file and nothing else.

use dioxus::prelude::*;

use crate::domain::editor_text;

/// Controlled editor over a shared text signal.
/// `on_change` fires after every accepted edit (the app autosaves there).
#[component]
pub fn Editor(text: Signal<String>, on_change: EventHandler<String>) -> Element {
    // JS reads the live textarea selection. Offsets come back in UTF-16
    // code units (the webview's unit), so they are converted below.
    let selection_js = "(() => { const el = document.getElementById('tratebly-editor'); \
                        return el ? [el.selectionStart, el.selectionEnd] : null; })()";

    let apply = move |kind: &'static str| {
        let mut text = text;
        let on_change = on_change;
        spawn(async move {
            let current = text.peek().clone();
            let (mut start, mut end) = (0usize, current.len());
            if let Ok(value) = document::eval(selection_js).await {
                if let Some(pair) = value.as_array() {
                    // pair[0], pair[1] are UTF-16 offsets into the textarea.
                    let s = pair.first().and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                    let e = pair.get(1).and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                    start = utf16_offset_to_byte(&current, s);
                    end = utf16_offset_to_byte(&current, e);
                }
            }
            let (next, sel_start, sel_end) = apply_format(&current, start, end, kind);
            text.set(next.clone());
            on_change.call(next);
            // Restore the selection in the webview textarea. Byte offsets
            // are converted back to UTF-16 units JS-side.
            let js_start = byte_offset_to_utf16(&text.peek(), sel_start);
            let js_end = byte_offset_to_utf16(&text.peek(), sel_end);
            let script = format!(
                "(() => {{ const el = document.getElementById('tratebly-editor'); \
                 if (el) {{ el.focus(); el.setSelectionRange({js_start}, {js_end}); }} }})()"
            );
            let _ = document::eval(&script).await;
        });
    };

    rsx! {
        div { class: "editor" ,
            div { class: "editor-toolbar" ,
                button { onclick: move |_| apply("bold"), "Bold" }
                button { onclick: move |_| apply("italic"), "Italic" }
                button { onclick: move |_| apply("code"), "Code" }
                button { onclick: move |_| apply("heading"), "Heading" }
                button { onclick: move |_| apply("bullet"), "Bullet" }
            }
            textarea {
                id: "tratebly-editor",
                class: "editor-area",
                dir: "auto",
                lang: "auto",
                spellcheck: "true",
                placeholder: "Type here — جرّب هنا بالعربية وEnglish معاً…",
                value: text.read().clone(),
                oninput: move |event| {
                    let value = event.value();
                    text.set(value.clone());
                    on_change.call(value);
                },
            }
        }
    }
}

/// Apply one toolbar format to `text` at byte range `start..end`.
/// Returns the new text and the byte range to select afterwards.
fn apply_format(text: &str, start: usize, end: usize, kind: &str) -> (String, usize, usize) {
    match kind {
        "bold" => editor_text::wrap_range(text, start, end, "**"),
        "italic" => editor_text::wrap_range(text, start, end, "*"),
        "code" => editor_text::wrap_range(text, start, end, "`"),
        "heading" => {
            let (out, pos) = editor_text::prefix_line(text, start, "# ");
            let len = pos + (end - start);
            (out, pos, len)
        }
        "bullet" => {
            let (out, pos) = editor_text::prefix_line(text, start, "- ");
            let len = pos + (end - start);
            (out, pos, len)
        }
        _ => (text.to_string(), start, end),
    }
}

/// Convert a UTF-16 code-unit offset (as JS reports it) to a byte offset
/// into `text`. Offsets past the end clamp to `text.len()`.
fn utf16_offset_to_byte(text: &str, utf16_offset: usize) -> usize {
    let mut units = 0usize;
    for (byte_idx, ch) in text.char_indices() {
        if units >= utf16_offset {
            return byte_idx;
        }
        units += ch.len_utf16();
    }
    text.len()
}

/// Convert a byte offset into `text` to a UTF-16 code-unit offset.
fn byte_offset_to_utf16(text: &str, byte_offset: usize) -> usize {
    let end = byte_offset.min(text.len());
    text[..end].chars().map(|c| c.len_utf16()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_conversion_handles_arabic_and_astral_chars() {
        // م = 1 UTF-16 unit / 2 bytes; 😀 = 2 units / 4 bytes.
        let text = "م😀a";
        assert_eq!(utf16_offset_to_byte(text, 0), 0);
        assert_eq!(utf16_offset_to_byte(text, 1), 2);
        assert_eq!(utf16_offset_to_byte(text, 3), 6);
        assert_eq!(utf16_offset_to_byte(text, 4), 7);
        assert_eq!(utf16_offset_to_byte(text, 99), text.len());
        assert_eq!(byte_offset_to_utf16(text, 2), 1);
        assert_eq!(byte_offset_to_utf16(text, 6), 3);
        assert_eq!(byte_offset_to_utf16(text, 7), 4);
    }

    #[test]
    fn bold_wraps_the_given_range() {
        let (out, start, end) = apply_format("hello world", 6, 11, "bold");
        assert_eq!(out, "hello **world**");
        assert_eq!(&out[start..end], "world");
    }
}
