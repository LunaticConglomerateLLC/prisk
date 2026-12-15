//! Deterministic fixture repositories for tests.
//!
//! Repositories are built with libgit2 plumbing only: no `git` executable, no
//! user configuration, no wall clock. The same calls always yield the same
//! object ids, on every platform. This crate is test support and is never part
//! of a release artefact.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::missing_panics_doc)]

pub mod untrusted;

use std::path::Path;

use git2::{Index, IndexEntry, IndexTime, Oid, Repository, Signature, Time};
use tempfile::TempDir;

/// One edit applied on top of a parent commit's tree.
#[derive(Debug, Clone)]
pub enum Change {
    File { path: Vec<u8>, content: Vec<u8> },
    Executable { path: Vec<u8>, content: Vec<u8> },
    Symlink { path: Vec<u8>, target: Vec<u8> },
    Gitlink { path: Vec<u8>, id: Oid },
    Delete { path: Vec<u8> },
}

impl Change {
    pub fn file(path: &str, content: &str) -> Self {
        Change::File {
            path: path.as_bytes().to_vec(),
            content: content.as_bytes().to_vec(),
        }
    }

    pub fn bytes(path: &[u8], content: &[u8]) -> Self {
        Change::File {
            path: path.to_vec(),
            content: content.to_vec(),
        }
    }

    pub fn delete(path: &str) -> Self {
        Change::Delete {
            path: path.as_bytes().to_vec(),
        }
    }
}

impl std::fmt::Debug for Fixture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Fixture")
            .field("commits", &self.counter)
            .finish_non_exhaustive()
    }
}

pub struct Fixture {
    dir: TempDir,
    repo: Repository,
    counter: i64,
}

impl Default for Fixture {
    fn default() -> Self {
        Self::new()
    }
}

impl Fixture {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().expect("temporary directory");
        let repo = Repository::init(dir.path()).expect("init repository");
        Fixture {
            dir,
            repo,
            counter: 0,
        }
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    pub fn repo(&self) -> &Repository {
        &self.repo
    }

    /// Creates a commit on top of `parents` (the first parent supplies the base tree).
    pub fn commit(&mut self, parents: &[Oid], changes: &[Change], message: &str) -> Oid {
        self.counter += 1;
        let mut index = self.repo.index().expect("repository index");
        index.clear().expect("clear index");
        if let Some(first) = parents.first() {
            let tree = self
                .repo
                .find_commit(*first)
                .expect("parent")
                .tree()
                .expect("tree");
            index.read_tree(&tree).expect("read tree");
        }
        for change in changes {
            apply(&mut index, change);
        }
        let tree_id = index.write_tree_to(&self.repo).expect("write tree");
        let tree = self.repo.find_tree(tree_id).expect("tree");
        let signature = Signature::new(
            "Fixture",
            "fixture@example.invalid",
            &Time::new(1_700_000_000 + self.counter, 0),
        )
        .expect("signature");
        let parents: Vec<_> = parents
            .iter()
            .map(|p| self.repo.find_commit(*p).expect("parent"))
            .collect();
        let refs: Vec<&git2::Commit<'_>> = parents.iter().collect();
        self.repo
            .commit(None, &signature, &signature, message, &tree, &refs)
            .expect("commit")
    }

    /// Creates or moves a branch.
    pub fn branch(&self, name: &str, target: Oid) {
        self.repo
            .reference(&format!("refs/heads/{name}"), target, true, "fixture")
            .expect("branch");
    }

    /// Stores a blob and returns its id.
    pub fn blob(&self, content: &[u8]) -> Oid {
        self.repo.blob(content).expect("blob")
    }
}

fn entry(path: &[u8], mode: u32, id: Oid, size: usize) -> IndexEntry {
    IndexEntry {
        ctime: IndexTime::new(0, 0),
        mtime: IndexTime::new(0, 0),
        dev: 0,
        ino: 0,
        mode,
        uid: 0,
        gid: 0,
        file_size: u32::try_from(size).unwrap_or(0),
        id,
        flags: 0,
        flags_extended: 0,
        path: path.to_vec(),
    }
}

fn apply(index: &mut Index, change: &Change) {
    match change {
        Change::File { path, content } => {
            index
                .add_frombuffer(
                    &entry(path, 0o100_644, Oid::ZERO_SHA1, content.len()),
                    content,
                )
                .expect("add");
        }
        Change::Executable { path, content } => {
            index
                .add_frombuffer(
                    &entry(path, 0o100_755, Oid::ZERO_SHA1, content.len()),
                    content,
                )
                .expect("add");
        }
        Change::Symlink { path, target } => {
            index
                .add_frombuffer(
                    &entry(path, 0o120_000, Oid::ZERO_SHA1, target.len()),
                    target,
                )
                .expect("add");
        }
        Change::Gitlink { path, id } => {
            index
                .add(&entry(path, 0o160_000, *id, 0))
                .expect("add gitlink");
        }
        Change::Delete { path } => {
            let text = std::str::from_utf8(path).expect("utf-8 path for delete");
            index.remove_path(Path::new(text)).expect("remove");
        }
    }
}

impl Fixture {
    fn loose_object_path(&self, id: Oid) -> std::path::PathBuf {
        let hex = id.to_string();
        let (dir, file) = hex.split_at(2);
        self.dir
            .path()
            .join(".git")
            .join("objects")
            .join(dir)
            .join(file)
    }

    fn make_writable(path: &Path) {
        let mut permissions = std::fs::metadata(path).expect("loose object").permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        std::fs::set_permissions(path, permissions).expect("make writable");
    }

    /// Deletes a loose object from disk, simulating a partial clone.
    pub fn remove_loose_object(&self, id: Oid) {
        let path = self.loose_object_path(id);
        #[cfg(windows)]
        Self::make_writable(&path);
        std::fs::remove_file(path).expect("remove object");
    }

    /// Cuts a loose object's compressed stream in half. libgit2 1.9.7 never
    /// returns from reading it (libgit2/libgit2#7342).
    pub fn truncate_loose_object(&self, id: Oid) {
        let path = self.loose_object_path(id);
        let full = std::fs::read(&path).expect("loose object");
        Self::make_writable(&path);
        let half = full.get(..full.len() / 2).expect("half of an object");
        std::fs::write(&path, half).expect("truncate object");
    }
}

/// `count` lines of the form `line 1`, `line 2`, ...
pub fn numbered_lines(count: usize) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    for i in 1..=count {
        let _ = writeln!(out, "line {i}");
    }
    out
}

/// The standard fixture used by golden and cross-platform determinism tests:
/// branches `base` and `head` with one change of every interesting kind.
pub fn standard_fixture() -> Fixture {
    let mut fx = Fixture::new();
    let base = fx.commit(
        &[],
        &[
            Change::file("src/lib.rs", "pub fn a() {}\n"),
            Change::file("src/old.go", "package old\n"),
            Change::file("README.md", "# Title\n"),
            Change::file("docs/guide.md", "one\ntwo\n"),
            Change::file("Cargo.lock", "# lock\n"),
        ],
        "base",
    );
    let head = fx.commit(
        &[base],
        &[
            Change::file("src/lib.rs", "pub fn a() {}\npub fn b() {}\n"),
            Change::file("src/new.go", "package news\n"),
            Change::delete("src/old.go"),
            Change::file("README.md", "# Title\n\nmore\n"),
            Change::file("tests/it.rs", "#[test]\nfn t() {}\n"),
            Change::bytes(b"assets/logo.png", &[0x89, b'P', b'N', b'G', 0, 1, 2]),
            Change::Symlink {
                path: b"link".to_vec(),
                target: b"README.md".to_vec(),
            },
            Change::bytes("caf\u{e9}.md".as_bytes(), b"accent\n"),
            Change::bytes(b"bad\xff.md", b"not utf-8 name\n"),
        ],
        "head",
    );
    fx.branch("base", base);
    fx.branch("head", head);
    fx
}

/// A repository whose head touches manifests, lockfiles and execution
/// surfaces, for exercising the language-agnostic detectors.
pub fn manifest_fixture() -> Fixture {
    let mut fx = Fixture::new();
    let base = fx.commit(
        &[],
        &[
            Change::file(
                "package.json",
                "{\"dependencies\":{\"left-pad\":\"1.0.0\"},\"scripts\":{\"test\":\"jest\"}}\n",
            ),
            Change::file("requirements.txt", "flask==2.0\n"),
            Change::file("package-lock.json", "{}\n"),
            Change::file("Cargo.lock", "# lock\n"),
            Change::file(
                "svc/pyproject.toml",
                "[project]\ndependencies = [\"requests>=2\"]\n",
            ),
        ],
        "base",
    );
    let head = fx.commit(
        &[base],
        &[
            Change::file(
                "package.json",
                "{\"dependencies\":{\"left-pad\":\"1.3.0\",\"chalk\":\"^5\"},\"scripts\":{\"test\":\"jest\",\"postinstall\":\"node setup.js\"}}\n",
            ),
            Change::file("requirements.txt", "flask==2.1\nnumpy>=1\n"),
            Change::file("Cargo.lock", "# lock changed\n"),
            Change::file("svc/pyproject.toml", "[project\nbroken"),
            Change::file(".github/workflows/ci.yml", "on: push\n"),
            Change::file("Dockerfile", "FROM scratch\n"),
            Change::file("scripts/run.sh", "#!/bin/sh\n"),
            Change::file("CODEOWNERS", "* @team\n"),
        ],
        "head",
    );
    fx.branch("base", base);
    fx.branch("head", head);
    fx
}

/// TypeScript, JavaScript and Python changes: definitions, test weakening,
/// a syntax error, a language without a pack, and a deleted test file.
pub fn code_fixture() -> Fixture {
    let mut fx = Fixture::new();
    let base = fx.commit(
        &[],
        &[
            Change::file(
                "src/api.ts",
                "export function load(id: string) { return id; }\nexport function gone() {}\n",
            ),
            Change::file("src/util.js", "function helper(a) { return a; }\n"),
            Change::file(
                "pkg/service.py",
                "class Service:\n    def run(self, x):\n        return x\n",
            ),
            Change::file(
                "tests/api.test.js",
                "it('a', () => {\n  expect(load(1)).toBe(1);\n  expect(load(2)).toBe(2);\n});\n",
            ),
            Change::file(
                "tests/test_service.py",
                "def test_run():\n    assert Service().run(1) == 1\n",
            ),
            Change::file("cmd/old_test.go", "package main\n"),
            Change::file("src/broken.js", "function ok() {}\n"),
        ],
        "base",
    );
    let head = fx.commit(
        &[base],
        &[
            Change::file(
                "src/api.ts",
                "export function load(id: string, strict: boolean) { return id; }\nexport class Cache {}\n",
            ),
            Change::file("src/util.js", "function helper(a) { return a + 1; }\n"),
            Change::file(
                "pkg/service.py",
                "class Service:\n    def run(self, x, y=0):\n        return x\n",
            ),
            Change::file(
                "tests/api.test.js",
                "it.skip('a', () => {\n  expect(load(1)).toBeTruthy();\n});\n",
            ),
            Change::file(
                "tests/test_service.py",
                "import pytest\n@pytest.mark.skip\ndef test_run():\n    pass\n",
            ),
            Change::delete("cmd/old_test.go"),
            Change::file("src/broken.js", "function ok( {\n"),
        ],
        "head",
    );
    fx.branch("base", base);
    fx.branch("head", head);
    fx
}
