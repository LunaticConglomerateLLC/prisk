//! Manifest/lockfile pairing: which lockfile and manifest changes travel
//! together. Ecosystem tables are data, versioned with the manifest detector.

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pairing {
    LockfileWithoutManifest { path: String, ecosystem: Ecosystem },
    ManifestWithoutLockfile { path: String, ecosystem: Ecosystem },
}

fn is_same_or_descendant(dir: &str, of: &str) -> bool {
    of.is_empty() || dir == of || dir.strip_prefix(of).is_some_and(|r| r.starts_with('/'))
}

#[must_use]
pub fn pairing(touched: &[Touched<'_>]) -> Vec<Pairing> {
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
                if !paired {
                    out.push(Pairing::ManifestWithoutLockfile {
                        path: item.path.to_owned(),
                        ecosystem: *eco,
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
