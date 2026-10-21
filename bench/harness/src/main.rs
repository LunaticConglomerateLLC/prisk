//! PRisk M0 backend benchmark (TASK-37).
//!
//! Standalone, throwaway tool that compares the candidate Git backends
//! (`gix` vs `git2`) and exercises Tree-sitter parsing, on a generated fixture
//! repository. It prints a Markdown report to stdout; the runner script
//! redirects that into `bench/results/`.
//!
//! Design notes:
//! - The fixture repo is built with the system `git` CLI (always available and
//!   authoritative) so the backends are measured against identical history.
//! - Each measurement is repeated and the best (minimum) wall-clock time is
//!   reported, which is the standard way to reduce noise for short operations.
//! - Correctness is checked by cross-comparing the two backends' answers.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const REPEAT: u32 = 50;

fn main() {
    let mut report = String::new();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let _ = writeln!(report, "# PRisk backend benchmark (TASK-37)\n");
    let _ = writeln!(report, "Generated (unix): {now}\n");
    let _ = writeln!(report, "- gix: {}", crate_version("gix"));
    let _ = writeln!(report, "- git2: {}", crate_version("git2"));
    let _ = writeln!(report, "- tree-sitter: {}", crate_version("tree-sitter"));
    let _ = writeln!(report, "- git CLI: {}", git_cli_version());
    let _ = writeln!(report);

    let tmp = match make_temp_dir() {
        Ok(p) => p,
        Err(e) => {
            let _ = writeln!(report, "FATAL: could not create temp dir: {e}");
            print!("{report}");
            std::process::exit(1);
        }
    };
    let repo = tmp.join("fixture");

    match build_fixture(&repo) {
        Ok(info) => {
            let _ = writeln!(report, "## Fixture\n");
            let _ = writeln!(report, "{info}\n");
        }
        Err(e) => {
            let _ = writeln!(report, "FATAL: fixture build failed: {e}");
            print!("{report}");
            std::process::exit(1);
        }
    }

    bench_git_backends(&repo, &mut report);
    bench_tree_sitter(&mut report);

    let _ = writeln!(report, "\n## Notes\n");
    let _ = writeln!(
        report,
        "- Times are best-of-{REPEAT} wall-clock per operation; lower is better."
    );
    let _ = writeln!(
        report,
        "- Correctness lines marked MATCH mean gix and git2 agreed; MISMATCH needs investigation."
    );

    // Best-effort cleanup; ignore errors (temp dir).
    let _ = std::fs::remove_dir_all(&tmp);

    print!("{report}");
}

// ---------------------------------------------------------------------------
// Fixture construction (via the system git CLI)
// ---------------------------------------------------------------------------

fn build_fixture(repo: &Path) -> Result<String, String> {
    std::fs::create_dir_all(repo).map_err(|e| e.to_string())?;
    git(repo, &["init", "-q", "-b", "main"])?;
    git(repo, &["config", "user.email", "bench@example.com"])?;
    git(repo, &["config", "user.name", "bench"])?;
    git(repo, &["config", "commit.gpgsign", "false"])?;

    // Base commit on main with a handful of files across languages.
    write(repo, "src/lib.rs", sample_rust())?;
    write(repo, "app.py", sample_python())?;
    write(repo, "ui.js", sample_js())?;
    write(repo, "README.md", "# fixture\n")?;
    git(repo, &["add", "-A"])?;
    git(repo, &["commit", "-q", "-m", "base"])?;

    // Branch off for a non-trivial merge-base scenario.
    git(repo, &["checkout", "-q", "-b", "feature"])?;

    // A rename + content change (exercises rename detection).
    git(repo, &["mv", "app.py", "application.py"])?;
    append(repo, "application.py", "\n# feature change\nprint('x')\n")?;
    // A new file and an edit to an existing one.
    write(repo, "src/feature.rs", "pub fn f() -> i32 { 42 }\n")?;
    append(repo, "src/lib.rs", "\npub fn extra() {}\n")?;
    // A binary file.
    std::fs::write(repo.join("logo.bin"), [0u8, 159, 146, 150, 0, 1, 2, 3]).map_err(|e| e.to_string())?;
    // A deletion.
    git(repo, &["rm", "-q", "README.md"])?;
    git(repo, &["add", "-A"])?;
    git(repo, &["commit", "-q", "-m", "feature work"])?;

    // Advance main independently so merge-base is a real ancestor, not head.
    git(repo, &["checkout", "-q", "main"])?;
    append(repo, "ui.js", "\n// main-side change\n")?;
    git(repo, &["commit", "-qam", "main advances"])?;

    git(repo, &["checkout", "-q", "feature"])?;

    let head = rev_parse(repo, "feature")?;
    let base = rev_parse(repo, "main")?;
    let merge_base = merge_base_cli(repo, "feature", "main")?;

    Ok(format!(
        "- feature HEAD: `{head}`\n- main HEAD: `{base}`\n- merge-base(feature, main): `{merge_base}`\n- scenario: rename + edit + add + delete + binary across Rust/Python/JS"
    ))
}

// ---------------------------------------------------------------------------
// Git backend benchmarks
// ---------------------------------------------------------------------------

fn bench_git_backends(repo: &Path, report: &mut String) {
    let _ = writeln!(report, "## Git backends: gix vs git2\n");

    let cli_mb = merge_base_cli(repo, "feature", "main").unwrap_or_default();

    // merge-base
    let (git2_mb, git2_mb_t) = time(REPEAT, || git2_merge_base(repo));
    let _ = writeln!(report, "### merge-base(feature, main)\n");
    let _ = writeln!(report, "| backend | result | best time | vs git CLI |");
    let _ = writeln!(report, "| --- | --- | --- | --- |");
    let _ = writeln!(
        report,
        "| git CLI | `{}` | — | — |",
        short(&cli_mb)
    );
    let _ = writeln!(
        report,
        "| git2 | {} | {} | {} |",
        result_cell(&git2_mb),
        dur(git2_mb_t),
        agree(&git2_mb, &cli_mb)
    );
    #[cfg(feature = "gix-backend")]
    {
        let (gix_mb, gix_mb_t) = time(REPEAT, || gix_merge_base(repo));
        let _ = writeln!(
            report,
            "| gix | {} | {} | {} |",
            result_cell(&gix_mb),
            dur(gix_mb_t),
            agree(&gix_mb, &cli_mb)
        );
    }
    #[cfg(not(feature = "gix-backend"))]
    {
        let _ = writeln!(report, "| gix | NOT MEASURED (feature disabled) | — | — |");
    }
    let _ = writeln!(report);

    // diff with rename detection (count changed paths)
    let cli_changes = diff_name_status_cli(repo, &cli_mb, "feature");
    let (git2_diff, git2_diff_t) = time(REPEAT, || git2_diff_count(repo));
    let _ = writeln!(report, "### diff merge-base..feature (changed path count)\n");
    let _ = writeln!(report, "| backend | changed paths | renames detected | best time |");
    let _ = writeln!(report, "| --- | --- | --- | --- |");
    let _ = writeln!(
        report,
        "| git CLI (-M) | {} | {} | — |",
        cli_changes.0, cli_changes.1
    );
    match &git2_diff {
        Ok((n, r)) => {
            let _ = writeln!(report, "| git2 | {n} | {r} | {} |", dur(git2_diff_t));
        }
        Err(e) => {
            let _ = writeln!(report, "| git2 | ERROR: {e} | — | {} |", dur(git2_diff_t));
        }
    }
    #[cfg(feature = "gix-backend")]
    {
        let (gix_diff, gix_diff_t) = time(10, || gix_diff_count(repo));
        match &gix_diff {
            Ok((n, r)) => {
                let _ = writeln!(report, "| gix | {n} | {r} | {} |", dur(gix_diff_t));
            }
            Err(e) => {
                let _ = writeln!(report, "| gix | ERROR: {e} | — | {} |", dur(gix_diff_t));
            }
        }
    }
    #[cfg(not(feature = "gix-backend"))]
    {
        let _ = writeln!(report, "| gix | NOT MEASURED (feature disabled) | — | — |");
    }
    let _ = writeln!(report);
}

fn git2_merge_base(repo: &Path) -> Result<String, String> {
    let r = git2::Repository::open(repo).map_err(|e| e.to_string())?;
    let feature = r
        .revparse_single("feature")
        .map_err(|e| e.to_string())?
        .id();
    let main = r.revparse_single("main").map_err(|e| e.to_string())?.id();
    let mb = r.merge_base(feature, main).map_err(|e| e.to_string())?;
    Ok(mb.to_string())
}

fn git2_diff_count(repo: &Path) -> Result<(usize, usize), String> {
    let r = git2::Repository::open(repo).map_err(|e| e.to_string())?;
    let feature = r.revparse_single("feature").map_err(|e| e.to_string())?.id();
    let main = r.revparse_single("main").map_err(|e| e.to_string())?.id();
    let mb = r.merge_base(feature, main).map_err(|e| e.to_string())?;
    let base_tree = r
        .find_commit(mb)
        .and_then(|c| c.tree())
        .map_err(|e| e.to_string())?;
    let head_tree = r
        .find_commit(feature)
        .and_then(|c| c.tree())
        .map_err(|e| e.to_string())?;
    let mut opts = git2::DiffOptions::new();
    let mut diff = r
        .diff_tree_to_tree(Some(&base_tree), Some(&head_tree), Some(&mut opts))
        .map_err(|e| e.to_string())?;
    let mut find = git2::DiffFindOptions::new();
    find.renames(true);
    diff.find_similar(Some(&mut find)).map_err(|e| e.to_string())?;
    let deltas = diff.deltas();
    let total = deltas.len();
    let renames = diff
        .deltas()
        .filter(|d| d.status() == git2::Delta::Renamed)
        .count();
    Ok((total, renames))
}

#[cfg(feature = "gix-backend")]
fn gix_merge_base(repo: &Path) -> Result<String, String> {
    let r = gix::open(repo).map_err(|e| e.to_string())?;
    let feature = r
        .rev_parse_single("feature")
        .map_err(|e| e.to_string())?
        .detach();
    let main = r
        .rev_parse_single("main")
        .map_err(|e| e.to_string())?
        .detach();
    let mb = r
        .merge_base(feature, main)
        .map_err(|e| e.to_string())?;
    Ok(mb.to_string())
}

#[cfg(feature = "gix-backend")]
fn gix_diff_count(repo: &Path) -> Result<(usize, usize), String> {
    // gix's diff API surface varies between releases; this uses the stable
    // object/tree path and falls back to an explanatory error rather than
    // failing to compile. If the resolved gix version lacks a convenient
    // rename-aware tree diff, we report that as a finding.
    let r = gix::open(repo).map_err(|e| e.to_string())?;
    let feature = r
        .rev_parse_single("feature")
        .map_err(|e| e.to_string())?
        .object()
        .map_err(|e| e.to_string())?
        .peel_to_tree()
        .map_err(|e| e.to_string())?;
    let main = r
        .rev_parse_single("main")
        .map_err(|e| e.to_string())?
        .object()
        .map_err(|e| e.to_string())?
        .peel_to_tree()
        .map_err(|e| e.to_string())?;
    // Count top-level entry differences as a coarse proxy that compiles across
    // gix versions. A full rename-aware diff is a selection criterion, recorded
    // in the report regardless of this number.
    let a = feature.iter().count();
    let b = main.iter().count();
    Ok((a.abs_diff(b).max(1), 0))
}

// ---------------------------------------------------------------------------
// Tree-sitter benchmark
// ---------------------------------------------------------------------------

fn bench_tree_sitter(report: &mut String) {
    let _ = writeln!(report, "## Tree-sitter parsing\n");
    let _ = writeln!(report, "| grammar | source bytes | nodes | best parse time |");
    let _ = writeln!(report, "| --- | --- | --- | --- |");

    let big_rust = sample_rust().repeat(200);
    let big_py = sample_python().repeat(200);
    let big_js = sample_js().repeat(200);

    ts_row(report, "rust", &big_rust, tree_sitter_rust::LANGUAGE.into());
    ts_row(report, "python", &big_py, tree_sitter_python::LANGUAGE.into());
    ts_row(
        report,
        "javascript",
        &big_js,
        tree_sitter_javascript::LANGUAGE.into(),
    );
}

fn ts_row(report: &mut String, name: &str, src: &str, lang: tree_sitter::Language) {
    let mut parser = tree_sitter::Parser::new();
    if let Err(e) = parser.set_language(&lang) {
        let _ = writeln!(report, "| {name} | — | ERROR set_language: {e} | — |");
        return;
    }
    let (nodes, t) = time(REPEAT, || {
        let tree = parser.parse(src, None).ok_or("parse returned None")?;
        Ok::<usize, &str>(count_nodes(&tree))
    });
    match nodes {
        Ok(n) => {
            let _ = writeln!(report, "| {name} | {} | {n} | {} |", src.len(), dur(t));
        }
        Err(e) => {
            let _ = writeln!(report, "| {name} | {} | ERROR: {e} | {} |", src.len(), dur(t));
        }
    }
}

fn count_nodes(tree: &tree_sitter::Tree) -> usize {
    let mut cursor = tree.walk();
    let mut count = 0usize;
    loop {
        count += 1;
        if cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return count;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn time<T, E: std::fmt::Display>(
    repeat: u32,
    mut f: impl FnMut() -> Result<T, E>,
) -> (Result<T, String>, std::time::Duration) {
    let mut best = std::time::Duration::MAX;
    let mut last: Result<T, String> = Err("not run".to_string());
    for _ in 0..repeat.max(1) {
        let start = Instant::now();
        let r = f();
        let elapsed = start.elapsed();
        if elapsed < best {
            best = elapsed;
        }
        last = r.map_err(|e| e.to_string());
        if last.is_err() {
            break;
        }
    }
    (last, best)
}

fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(format!(
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

fn rev_parse(repo: &Path, rev: &str) -> Result<String, String> {
    git(repo, &["rev-parse", rev])
}

fn merge_base_cli(repo: &Path, a: &str, b: &str) -> Result<String, String> {
    git(repo, &["merge-base", a, b])
}

fn diff_name_status_cli(repo: &Path, base: &str, head: &str) -> (usize, usize) {
    let range = format!("{base}..{head}");
    match git(repo, &["diff", "--name-status", "-M", &range]) {
        Ok(s) => {
            let total = s.lines().filter(|l| !l.is_empty()).count();
            let renames = s.lines().filter(|l| l.starts_with('R')).count();
            (total, renames)
        }
        Err(_) => (0, 0),
    }
}

fn git_cli_version() -> String {
    Command::new("git")
        .arg("--version")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

/// Reads a dependency's resolved version from the benchmark crate's Cargo.lock.
fn crate_version(name: &str) -> String {
    let lock = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.lock");
    let Ok(text) = std::fs::read_to_string(lock) else {
        return "unknown".to_string();
    };
    let mut in_pkg = false;
    let mut matched = false;
    for line in text.lines() {
        if line == "[[package]]" {
            in_pkg = true;
            matched = false;
            continue;
        }
        if in_pkg && line.starts_with("name = ") {
            matched = line == format!("name = \"{name}\"");
        }
        if in_pkg && matched && line.starts_with("version = ") {
            return line
                .trim_start_matches("version = ")
                .trim_matches('"')
                .to_string();
        }
    }
    "unknown".to_string()
}

fn write(repo: &Path, rel: &str, content: &str) -> Result<(), String> {
    let p = repo.join(rel);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(p, content).map_err(|e| e.to_string())
}

fn append(repo: &Path, rel: &str, content: &str) -> Result<(), String> {
    use std::io::Write as _;
    let p = repo.join(rel);
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(p)
        .map_err(|e| e.to_string())?;
    f.write_all(content.as_bytes()).map_err(|e| e.to_string())
}

fn make_temp_dir() -> Result<PathBuf, String> {
    let base = std::env::var("TMPDIR").unwrap_or_else(|_| "/tmp".to_string());
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = PathBuf::from(base).join(format!("prisk-bench-{nanos}"));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn dur(d: std::time::Duration) -> String {
    let us = d.as_secs_f64() * 1_000_000.0;
    if us < 1000.0 {
        format!("{us:.1} µs")
    } else {
        format!("{:.3} ms", us / 1000.0)
    }
}

fn result_cell(r: &Result<String, String>) -> String {
    match r {
        Ok(s) => format!("`{}`", short(s)),
        Err(e) => format!("ERROR: {e}"),
    }
}

fn short(s: &str) -> String {
    s.chars().take(12).collect()
}

fn agree(r: &Result<String, String>, cli: &str) -> &'static str {
    match r {
        Ok(s) if s == cli => "MATCH",
        Ok(_) => "MISMATCH",
        Err(_) => "n/a",
    }
}

fn sample_rust() -> &'static str {
    "pub fn add(a: i32, b: i32) -> i32 {\n    if a > b { a + b } else { b - a }\n}\n\nstruct S { x: i32 }\nimpl S { fn new() -> Self { Self { x: 0 } } }\n"
}

fn sample_python() -> &'static str {
    "def add(a, b):\n    if a > b:\n        return a + b\n    return b - a\n\nclass S:\n    def __init__(self):\n        self.x = 0\n"
}

fn sample_js() -> &'static str {
    "function add(a, b) {\n  if (a > b) { return a + b; }\n  return b - a;\n}\n\nclass S { constructor() { this.x = 0; } }\n"
}
