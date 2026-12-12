//! The human-readable view. It is derived from the JSON document alone and
//! treats every string that came from the repository as untrusted.

use std::fmt::Write as _;

use prisk_core::canon::Json;

/// Quotes a repository-originated string and escapes everything that could
/// forge or hide terminal output.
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

fn is_invisible(c: char) -> bool {
    matches!(
        u32::from(c),
        0xAD | 0x61C | 0x180E | 0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x206F | 0xFEFF
            | 0xFFF9..=0xFFFB | 0xE0000..=0xE007F
    )
}

fn short(id: Option<&str>) -> String {
    id.unwrap_or("?").chars().take(12).collect()
}

fn int(value: Option<&Json>) -> i64 {
    value.and_then(Json::as_int).unwrap_or(0)
}

/// `permille` of 1000 rendered with one decimal and integer arithmetic only.
pub fn percent(permille: i64) -> String {
    format!("{}.{}%", permille / 10, permille % 10)
}

pub fn text(doc: &Json) -> String {
    let mut out = String::new();
    let input = doc.get("input");
    let tool = doc.get("tool");
    let summary = doc.get("summary");
    let _ = writeln!(
        out,
        "prisk {} - {}",
        tool.and_then(|t| t.get("version"))
            .and_then(Json::as_str)
            .unwrap_or("?"),
        doc.get("schema").and_then(Json::as_str).unwrap_or("?")
    );
    let _ = writeln!(
        out,
        "range: {}..{} (base {})",
        short(
            input
                .and_then(|i| i.get("merge_base"))
                .and_then(Json::as_str)
        ),
        short(input.and_then(|i| i.get("head")).and_then(Json::as_str)),
        short(input.and_then(|i| i.get("base")).and_then(Json::as_str)),
    );
    let _ = writeln!(
        out,
        "files: {}, gaps: {}",
        int(summary.and_then(|s| s.get("files"))),
        int(summary.and_then(|s| s.get("gaps")))
    );
    let detection = input
        .and_then(|i| i.get("diff"))
        .and_then(|d| d.get("rename_detection"))
        .and_then(Json::as_str);
    if detection == Some("skipped") {
        let _ = writeln!(
            out,
            "rename detection skipped: renamed paths may appear as a deletion plus an addition"
        );
    }
    write_lines(&mut out, summary);
    write_gaps(&mut out, doc);
    write_facts(&mut out, doc);
    let _ = write!(
        out,
        "digest: {}",
        doc.get("digest").and_then(Json::as_str).unwrap_or("?")
    );
    out
}

fn write_lines(out: &mut String, summary: Option<&Json>) {
    if let Some(Json::Obj(roles)) = summary.and_then(|s| s.get("lines_by_role")) {
        let parts: Vec<String> = roles
            .iter()
            .filter_map(|(role, n)| n.as_int().filter(|n| *n > 0).map(|n| format!("{role} {n}")))
            .collect();
        if !parts.is_empty() {
            let _ = writeln!(out, "changed lines by role: {}", parts.join(", "));
        }
    }
    match summary
        .and_then(|s| s.get("production_code_permille"))
        .and_then(Json::as_int)
    {
        Some(permille) => {
            let _ = writeln!(
                out,
                "production code: {} of known changed lines",
                percent(permille)
            );
        }
        None => {
            let _ = writeln!(out, "production code: unknown (no line counts available)");
        }
    }
    let unknown = int(summary.and_then(|s| s.get("lines_unknown_files")));
    if unknown > 0 {
        let _ = writeln!(out, "files without line counts: {unknown}");
    }
}

fn write_gaps(out: &mut String, doc: &Json) {
    let entries = doc.get("ledger").and_then(Json::as_arr).unwrap_or_default();
    let gaps: Vec<&Json> = entries
        .iter()
        .filter(|e| {
            !matches!(
                e.get("disposition").and_then(Json::as_str),
                Some("analysed" | "inventory_only")
            )
        })
        .collect();
    if gaps.is_empty() {
        return;
    }
    let _ = writeln!(out, "not analysed ({}):", gaps.len());
    for entry in gaps {
        let field = |name: &str| entry.get(name).and_then(Json::as_str).unwrap_or("-");
        let _ = writeln!(
            out,
            "  {} {} [{}] {}",
            field("disposition"),
            untrusted(field("path")),
            field("language"),
            field("reason"),
        );
    }
}

fn write_facts(out: &mut String, doc: &Json) {
    let facts = doc.get("facts").and_then(Json::as_arr).unwrap_or_default();
    if facts.is_empty() {
        return;
    }
    let _ = writeln!(out, "facts ({}):", facts.len());
    for fact in facts {
        let field = |name: &str| fact.get(name).and_then(Json::as_str).unwrap_or("-");
        let _ = writeln!(
            out,
            "  {} {} {}",
            field("kind"),
            untrusted(field("path")),
            untrusted(field("subject")),
        );
    }
}

#[cfg(test)]
mod tests;
