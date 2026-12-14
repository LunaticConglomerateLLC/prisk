//! Rendering of repository-originated strings for people and logs.

use std::fmt::Write as _;

/// Longest repository-originated string shown in diagnostics, in characters.
pub const DIAGNOSTIC_LIMIT: usize = 200;

/// Quotes a repository-originated string and escapes everything that could
/// forge or hide terminal output: control characters and invisible or
/// direction-changing format characters become `\u{..}`.
#[must_use]
pub fn untrusted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() || is_invisible(c) => {
                let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Like [`untrusted`], for text of unbounded length that may be echoed in a
/// diagnostic (library error messages, revision names): at most
/// [`DIAGNOSTIC_LIMIT`] characters are kept and a cut is marked.
#[must_use]
pub fn untrusted_bounded(text: &str) -> String {
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(DIAGNOSTIC_LIMIT).collect();
    let mut out = untrusted(&head);
    if chars.next().is_some() {
        out.push_str("...");
    }
    out
}

fn is_invisible(c: char) -> bool {
    matches!(
        u32::from(c),
        0xAD | 0x61C | 0x180E | 0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x206F | 0xFEFF
            | 0xFFF9..=0xFFFB | 0xE0000..=0xE007F
    )
}

#[cfg(test)]
mod tests;
