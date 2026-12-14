//! Manifest/lockfile pairing: which lockfile and manifest changes travel
//! together. Ecosystem tables are data, versioned with the manifest detector.
//!
//! A manifest change without a lockfile change is a concern only where a
//! lockfile governs that manifest. A project that commits no lockfile, a
//! template, or a fixture is not in that position, so the pairing consults the
//! head tree ([`Tree`]) and reports only governed manifests, saying how the
//! lockfile governs ([`Governance`]).

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ecosystem {
    Node,
    Python,
    Rust,
    Ruby,
    Php,
    Go,
}

impl Ecosystem {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Ecosystem::Node => "node",
            Ecosystem::Python => "python",
            Ecosystem::Rust => "rust",
            Ecosystem::Ruby => "ruby",
            Ecosystem::Php => "php",
            Ecosystem::Go => "go",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Manifest,
    Lockfile,
}

const TABLE: &[(&str, Ecosystem, FileKind)] = &[
    ("package.json", Ecosystem::Node, FileKind::Manifest),
    ("package-lock.json", Ecosystem::Node, FileKind::Lockfile),
    ("npm-shrinkwrap.json", Ecosystem::Node, FileKind::Lockfile),
    ("yarn.lock", Ecosystem::Node, FileKind::Lockfile),
    ("pnpm-lock.yaml", Ecosystem::Node, FileKind::Lockfile),
    ("bun.lock", Ecosystem::Node, FileKind::Lockfile),
    ("bun.lockb", Ecosystem::Node, FileKind::Lockfile),
    ("pyproject.toml", Ecosystem::Python, FileKind::Manifest),
    ("pipfile", Ecosystem::Python, FileKind::Manifest),
    ("poetry.lock", Ecosystem::Python, FileKind::Lockfile),
    ("uv.lock", Ecosystem::Python, FileKind::Lockfile),
    ("pipfile.lock", Ecosystem::Python, FileKind::Lockfile),
    ("pdm.lock", Ecosystem::Python, FileKind::Lockfile),
    ("cargo.toml", Ecosystem::Rust, FileKind::Manifest),
    ("cargo.lock", Ecosystem::Rust, FileKind::Lockfile),
    ("gemfile", Ecosystem::Ruby, FileKind::Manifest),
    ("gemfile.lock", Ecosystem::Ruby, FileKind::Lockfile),
    ("composer.json", Ecosystem::Php, FileKind::Manifest),
    ("composer.lock", Ecosystem::Php, FileKind::Lockfile),
    ("go.mod", Ecosystem::Go, FileKind::Manifest),
    ("go.sum", Ecosystem::Go, FileKind::Lockfile),
];

fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

#[must_use]
pub fn ecosystem_of(path: &str) -> Option<(Ecosystem, FileKind)> {
    let name = split(path).1.to_ascii_lowercase();
    TABLE
        .iter()
        .find(|(file, _, _)| *file == name)
        .map(|(_, eco, kind)| (*eco, *kind))
}

/// A changed path as the pairing sees it. `deps_changed` is `None` when the
/// format has no dependency parser, so nothing is claimed about it.
#[derive(Debug, Clone, Copy)]
pub struct Touched<'a> {
    pub path: &'a str,
    pub deps_changed: Option<bool>,
}

/// How a lockfile that was not touched relates to a manifest that was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Governance {
    /// The lockfile sits in the manifest's own directory.
    SameDirectory,
    /// The lockfile is in an ancestor directory whose workspace declaration
    /// lists the manifest's directory.
    WorkspaceMember,
    /// The lockfile is in an ancestor directory and whether it covers the
    /// manifest was not established: the ecosystem's workspace rules are not
    /// evaluated, or the declaration could not be read or understood.
    Unverified,
}

impl Governance {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Governance::SameDirectory => "same_directory",
            Governance::WorkspaceMember => "workspace_member",
            Governance::Unverified => "unverified",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pairing {
    LockfileWithoutManifest {
        path: String,
        ecosystem: Ecosystem,
    },
    ManifestWithoutLockfile {
        path: String,
        ecosystem: Ecosystem,
        governance: Governance,
    },
}

/// A head-tree file consulted by the pairing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content<'a> {
    Bytes(&'a [u8]),
    /// The file exists but its content was not read (too large, over budget,
    /// missing object, or not a regular file).
    Unreadable,
}

/// The existing files among [`lock_candidates`] and [`config_candidates`], by
/// head-tree path.
#[derive(Debug, Clone, Default)]
pub struct Tree<'a> {
    files: BTreeMap<&'a str, Content<'a>>,
}

impl<'a> Tree<'a> {
    pub fn new(files: impl IntoIterator<Item = (&'a str, Content<'a>)>) -> Self {
        Tree {
            files: files.into_iter().collect(),
        }
    }

    fn get(&self, path: &str) -> Option<Content<'a>> {
        self.files.get(path).copied()
    }
}

const LOCKFILES: &[(&str, Ecosystem)] = &[
    ("package-lock.json", Ecosystem::Node),
    ("npm-shrinkwrap.json", Ecosystem::Node),
    ("yarn.lock", Ecosystem::Node),
    ("pnpm-lock.yaml", Ecosystem::Node),
    ("bun.lock", Ecosystem::Node),
    ("bun.lockb", Ecosystem::Node),
    ("poetry.lock", Ecosystem::Python),
    ("uv.lock", Ecosystem::Python),
    ("Pipfile.lock", Ecosystem::Python),
    ("pdm.lock", Ecosystem::Python),
    ("Cargo.lock", Ecosystem::Rust),
    ("Gemfile.lock", Ecosystem::Ruby),
    ("composer.lock", Ecosystem::Php),
    ("go.sum", Ecosystem::Go),
];

/// Bounds on a workspace declaration read from the repository; beyond them
/// membership is reported as not verified rather than evaluated.
const MAX_PATTERNS: usize = 1_000;
const MAX_PATTERN_BYTES: usize = 512;

const PNPM_WORKSPACE: &str = "pnpm-workspace.yaml";
const PACKAGE_JSON: &str = "package.json";

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

/// The directory of `manifest` and each of its ancestors, deepest first, ending
/// with the repository root (`""`).
fn ancestors(manifest: &str) -> Vec<&str> {
    let mut dir = split(manifest).0;
    let mut out = vec![dir];
    while let Some((parent, _)) = dir.rsplit_once('/') {
        dir = parent;
        out.push(dir);
    }
    if !dir.is_empty() {
        out.push("");
    }
    out
}

/// Paths of the lockfiles that could govern `manifest`, in its directory and
/// every ancestor. Which of them exist is for the Git layer to look up.
#[must_use]
pub fn lock_candidates(manifest: &str) -> Vec<String> {
    let Some((eco, FileKind::Manifest)) = ecosystem_of(manifest) else {
        return Vec::new();
    };
    ancestors(manifest)
        .into_iter()
        .flat_map(|dir| {
            LOCKFILES
                .iter()
                .filter(move |(_, e)| *e == eco)
                .map(move |(name, _)| join(dir, name))
        })
        .collect()
}

/// Paths of the workspace declarations that decide whether the lockfile in
/// `dir` covers a nested manifest. Read only where a lockfile exists.
#[must_use]
pub fn config_candidates(lockfile: &str) -> Vec<String> {
    match ecosystem_of(lockfile) {
        Some((Ecosystem::Node, FileKind::Lockfile)) => {
            let dir = split(lockfile).0;
            vec![join(dir, PNPM_WORKSPACE), join(dir, PACKAGE_JSON)]
        }
        _ => Vec::new(),
    }
}

enum Membership {
    Member,
    NotMember,
    Unknown,
}

/// Whether the Node workspace declared in `dir` lists `relative`, the manifest's
/// directory relative to `dir`. Understands `pnpm-workspace.yaml` block lists
/// and the `workspaces` field of `package.json`; any other shape is `Unknown`.
fn node_membership(dir: &str, relative: &str, tree: &Tree<'_>) -> Membership {
    let mut patterns: Option<Vec<String>> = None;
    if let Some(content) = tree.get(&join(dir, PNPM_WORKSPACE)) {
        let Content::Bytes(bytes) = content else {
            return Membership::Unknown;
        };
        let Some(list) = pnpm_packages(bytes) else {
            return Membership::Unknown;
        };
        patterns = Some(list);
    }
    if let Some(content) = tree.get(&join(dir, PACKAGE_JSON)) {
        let Content::Bytes(bytes) = content else {
            return Membership::Unknown;
        };
        let Ok(value) = serde_json::from_slice::<serde_json::Value>(bytes) else {
            return Membership::Unknown;
        };
        let field = value
            .get("workspaces")
            .map(|w| w.get("packages").unwrap_or(w));
        match field {
            None => {}
            Some(serde_json::Value::Array(items)) => {
                let list: Option<Vec<String>> = items
                    .iter()
                    .map(|i| i.as_str().map(str::to_owned))
                    .collect();
                match list {
                    Some(list) => patterns.get_or_insert_with(Vec::new).extend(list),
                    None => return Membership::Unknown,
                }
            }
            Some(_) => return Membership::Unknown,
        }
    }
    let Some(patterns) = patterns else {
        return Membership::NotMember;
    };
    if patterns.len() > MAX_PATTERNS || patterns.iter().any(|p| p.len() > MAX_PATTERN_BYTES) {
        return Membership::Unknown;
    }
    let mut member = false;
    for pattern in &patterns {
        let (negated, body) = match pattern.strip_prefix('!') {
            Some(rest) => (true, rest),
            None => (false, pattern.as_str()),
        };
        match glob_matches(body, relative) {
            Some(true) => member = !negated,
            Some(false) => {}
            None => return Membership::Unknown,
        }
    }
    if member {
        Membership::Member
    } else {
        Membership::NotMember
    }
}

/// The `packages:` entries of a `pnpm-workspace.yaml`, when it uses plain block
/// lists; `None` for any other shape.
fn pnpm_packages(bytes: &[u8]) -> Option<Vec<String>> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut out = Vec::new();
    let mut in_packages = false;
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim_end();
        if line.trim().is_empty() {
            continue;
        }
        if !line.starts_with([' ', '\t', '-']) {
            in_packages = false;
            if let Some(rest) = line.strip_prefix("packages:") {
                if !rest.trim().is_empty() {
                    return None;
                }
                in_packages = true;
            }
            continue;
        }
        if in_packages {
            let item = line.trim_start().strip_prefix('-')?.trim();
            let unquoted = item
                .strip_prefix('\'')
                .and_then(|r| r.strip_suffix('\''))
                .or_else(|| item.strip_prefix('"').and_then(|r| r.strip_suffix('"')))
                .unwrap_or(item);
            out.push(unquoted.to_owned());
        }
    }
    Some(out)
}

/// Matches a directory against a workspace glob: `*` and `?` within a segment,
/// `**` as a whole segment for any number of segments. `None` when the pattern
/// uses syntax this does not evaluate.
fn glob_matches(pattern: &str, dir: &str) -> Option<bool> {
    if pattern.contains(['[', '{', '(', '\\']) {
        return None;
    }
    let pattern = pattern.trim_start_matches("./").trim_end_matches('/');
    let pattern = pattern.strip_suffix("/package.json").unwrap_or(pattern);
    let parts: Vec<&str> = pattern.split('/').collect();
    let dirs: Vec<&str> = if dir.is_empty() {
        Vec::new()
    } else {
        dir.split('/').collect()
    };
    Some(match_segments(&parts, &dirs))
}

fn match_segments(pattern: &[&str], dirs: &[&str]) -> bool {
    sequence_matches(pattern, dirs, |p, d| match_segment(p, d), |p| *p == "**")
}

fn match_segment(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    sequence_matches(&pattern, &text, |p, t| *p == '?' || p == t, |p| *p == '*')
}

/// Matches `pattern` against `text` where an item for which `any` holds stands
/// for zero or more text items. Linear in each length, with no backtracking, so
/// a hostile pattern cannot make it slow.
fn sequence_matches<P, T>(
    pattern: &[P],
    text: &[T],
    step: impl Fn(&P, &T) -> bool,
    any: impl Fn(&P) -> bool,
) -> bool {
    let mut reach = vec![false; text.len() + 1];
    if let Some(first) = reach.first_mut() {
        *first = true;
    }
    for item in pattern {
        let mut next = vec![false; text.len() + 1];
        if any(item) {
            let mut carry = false;
            for (i, reached) in reach.iter().enumerate() {
                carry = carry || *reached;
                if let Some(slot) = next.get_mut(i) {
                    *slot = carry;
                }
            }
        } else {
            for (i, t) in text.iter().enumerate() {
                if reach.get(i).copied().unwrap_or(false) && step(item, t) {
                    if let Some(slot) = next.get_mut(i + 1) {
                        *slot = true;
                    }
                }
            }
        }
        reach = next;
    }
    reach.last().copied().unwrap_or(false)
}

/// The lockfile, if any, that governs `manifest` according to the head tree.
fn governance(manifest: &str, eco: Ecosystem, tree: &Tree<'_>) -> Option<Governance> {
    let own = split(manifest).0;
    for dir in ancestors(manifest) {
        let has_lock = LOCKFILES
            .iter()
            .any(|(name, e)| *e == eco && tree.get(&join(dir, name)).is_some());
        if !has_lock {
            continue;
        }
        if dir == own {
            return Some(Governance::SameDirectory);
        }
        let relative = own
            .strip_prefix(dir)
            .map_or(own, |r| r.trim_start_matches('/'));
        match eco {
            Ecosystem::Node => match node_membership(dir, relative, tree) {
                Membership::Member => return Some(Governance::WorkspaceMember),
                Membership::NotMember => {}
                Membership::Unknown => return Some(Governance::Unverified),
            },
            Ecosystem::Python | Ecosystem::Rust => return Some(Governance::Unverified),
            Ecosystem::Ruby | Ecosystem::Php | Ecosystem::Go => {}
        }
    }
    None
}

fn is_same_or_descendant(dir: &str, of: &str) -> bool {
    of.is_empty() || dir == of || dir.strip_prefix(of).is_some_and(|r| r.starts_with('/'))
}

#[must_use]
pub fn pairing(touched: &[Touched<'_>], tree: &Tree<'_>) -> Vec<Pairing> {
    let classified: Vec<(&Touched<'_>, Ecosystem, FileKind)> = touched
        .iter()
        .filter_map(|t| ecosystem_of(t.path).map(|(eco, kind)| (t, eco, kind)))
        .collect();
    let mut out = Vec::new();
    for (item, eco, kind) in &classified {
        let dir = split(item.path).0;
        match kind {
            FileKind::Lockfile => {
                let paired = classified.iter().any(|(other, e, k)| {
                    *e == *eco
                        && *k == FileKind::Manifest
                        && is_same_or_descendant(split(other.path).0, dir)
                });
                if !paired {
                    out.push(Pairing::LockfileWithoutManifest {
                        path: item.path.to_owned(),
                        ecosystem: *eco,
                    });
                }
            }
            FileKind::Manifest => {
                if item.deps_changed != Some(true) {
                    continue;
                }
                let paired = classified.iter().any(|(other, e, k)| {
                    *e == *eco
                        && *k == FileKind::Lockfile
                        && is_same_or_descendant(dir, split(other.path).0)
                });
                if paired {
                    continue;
                }
                if let Some(governance) = governance(item.path, *eco, tree) {
                    out.push(Pairing::ManifestWithoutLockfile {
                        path: item.path.to_owned(),
                        ecosystem: *eco,
                        governance,
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| key(a).cmp(&key(b)));
    out
}

fn key(p: &Pairing) -> (&str, u8) {
    match p {
        Pairing::LockfileWithoutManifest { path, .. } => (path, 0),
        Pairing::ManifestWithoutLockfile { path, .. } => (path, 1),
    }
}

#[cfg(test)]
mod tests;
