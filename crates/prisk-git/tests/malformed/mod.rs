//! Malformed Git objects, fed to the acquisition layer.
//!
//! One entry point, [`exercise`], takes arbitrary bytes and builds a small
//! repository from them in a temporary directory: a malformed tree or commit
//! object, a tree whose entries are driven by the input, a loose object replaced
//! by another valid one (or emptied), or a corrupted packfile or index. It then runs [`prisk_git::acquire`]
//! twice. The only acceptable outcomes are an error or a change set, and the
//! same one both times: no panic, no hang and no resource blow-up.
//!
//! Shared by `tests/malformed_objects.rs` (a bounded, deterministic workload on
//! every `cargo test`) and by the `gitobjects` coverage-guided fuzz target in
//! `fuzz/`, which includes this file by path. Standard library, `git2`,
//! `tempfile`, `prisk-core` and `prisk-git` only.

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::format_push_string
)]

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use git2::{ObjectType, Oid, Repository};
use prisk_core::limits::Limits;
use prisk_git::{acquire, AcquireOptions};

/// The largest input any run is given; larger inputs are truncated.
pub const MAX_INPUT_BYTES: usize = 64 * 1024;

/// How the input is turned into a hostile repository. The first input byte
/// modulo [`Variant::COUNT`] selects one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// The input is the content of the head commit's tree object.
    RawTree,
    /// The input is the head commit object itself.
    RawCommit,
    /// The input drives the entries of a structurally framed tree.
    TreeEntries,
    /// A valid repository whose loose object file is replaced by another valid
    /// object or emptied.
    CorruptLoose,
    /// A valid repository packed into a packfile, which is then corrupted.
    CorruptPack,
}

impl Variant {
    pub const COUNT: usize = 5;
    pub const ALL: [Variant; Variant::COUNT] = [
        Variant::RawTree,
        Variant::RawCommit,
        Variant::TreeEntries,
        Variant::CorruptLoose,
        Variant::CorruptPack,
    ];

    fn of(selector: u8) -> Variant {
        Variant::ALL[usize::from(selector) % Variant::COUNT]
    }

    #[must_use]
    pub fn selector(self) -> u8 {
        self as u8
    }
}

fn options() -> AcquireOptions {
    AcquireOptions {
        limits: Limits {
            max_file_bytes: 32 * 1024,
            max_total_bytes: 128 * 1024,
            max_node_visits: 100_000,
            max_facts: 1_000,
            max_paths: 64,
        },
        rename_limit: 50,
    }
}

const IDENTITY: &str = "Fixture <fixture@example.invalid> 1700000000 +0000";

fn commit_bytes(tree: Oid, parent: Option<Oid>, message: &str) -> Vec<u8> {
    let mut out = format!("tree {tree}\n");
    if let Some(parent) = parent {
        out.push_str(&format!("parent {parent}\n"));
    }
    out.push_str(&format!(
        "author {IDENTITY}\ncommitter {IDENTITY}\n\n{message}\n"
    ));
    out.into_bytes()
}

fn tree_bytes(entries: &[(&[u8], &[u8], Oid)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (mode, name, id) in entries {
        out.extend_from_slice(mode);
        out.push(b' ');
        out.extend_from_slice(name);
        out.push(0);
        out.extend_from_slice(id.as_bytes());
    }
    out
}

struct Scaffold {
    dir: tempfile::TempDir,
    repo: Repository,
    base: Oid,
    head: Oid,
    blobs: Vec<Oid>,
    base_tree: Oid,
}

fn scaffold() -> Scaffold {
    let dir = tempfile::tempdir().expect("temporary directory");
    let repo = Repository::init_bare(dir.path()).expect("init");
    let odb = repo.odb().expect("odb");
    let one = odb.write(ObjectType::Blob, b"one\n").expect("blob");
    let two = odb.write(ObjectType::Blob, b"two\ntwo\n").expect("blob");
    let manifest = odb
        .write(ObjectType::Blob, br#"{"dependencies":{"a":"1"}}"#)
        .expect("blob");
    let base_tree = odb
        .write(
            ObjectType::Tree,
            &tree_bytes(&[
                (b"100644", b"a.txt", one),
                (b"100644", b"package.json", manifest),
            ]),
        )
        .expect("tree");
    let head_tree = odb
        .write(
            ObjectType::Tree,
            &tree_bytes(&[
                (b"100644", b"a.txt", two),
                (b"100644", b"b.txt", one),
                (b"100644", b"package.json", manifest),
            ]),
        )
        .expect("tree");
    let base = odb
        .write(ObjectType::Commit, &commit_bytes(base_tree, None, "base"))
        .expect("commit");
    let head = odb
        .write(
            ObjectType::Commit,
            &commit_bytes(head_tree, Some(base), "head"),
        )
        .expect("commit");
    drop(odb);
    Scaffold {
        dir,
        repo,
        base,
        head,
        blobs: vec![one, two, manifest],
        base_tree,
    }
}

/// A head commit on top of `base`, whose tree object is `tree`.
fn head_with_tree(s: &Scaffold, tree: Oid) -> Oid {
    s.repo
        .odb()
        .expect("odb")
        .write(
            ObjectType::Commit,
            &commit_bytes(tree, Some(s.base), "head"),
        )
        .expect("commit")
}

fn loose_path(root: &Path, id: Oid) -> PathBuf {
    let hex = id.to_string();
    let (dir, file) = hex.split_at(2);
    root.join("objects").join(dir).join(file)
}

fn overwrite(path: &Path, bytes: &[u8]) {
    if let Ok(metadata) = fs::metadata(path) {
        let mut permissions = metadata.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        let _ = fs::set_permissions(path, permissions);
    }
    if let Ok(mut file) = fs::File::create(path) {
        let _ = file.write_all(bytes);
    }
}

/// Entries of a tree built from `data`: each 1+ byte record chooses a mode, an
/// object and a name, so names such as `..`, `.git`, empty or NUL-bearing ones
/// and absent objects are all reachable.
fn tree_from(s: &Scaffold, data: &[u8]) -> Vec<u8> {
    const MODES: [&[u8]; 8] = [
        b"100644",
        b"100755",
        b"120000",
        b"160000",
        b"40000",
        b"0",
        b"100664",
        b"99999999999",
    ];
    let mut out = Vec::new();
    for record in data.chunks(12).take(64) {
        let Some((&head, name)) = record.split_first() else {
            continue;
        };
        let mode = MODES[usize::from(head) % MODES.len()];
        let id = match usize::from(head >> 3) % 4 {
            0 => s.blobs[usize::from(head >> 5) % s.blobs.len()],
            1 => s.base_tree,
            2 => s.base,
            _ => Oid::from_bytes(&[head; 20]).expect("20 bytes"),
        };
        let name: &[u8] = if usize::from(head >> 6) == 3 {
            b""
        } else {
            name
        };
        out.extend_from_slice(mode);
        out.push(b' ');
        out.extend_from_slice(name);
        out.push(0);
        out.extend_from_slice(id.as_bytes());
    }
    out
}

/// Replaces one loose object's file.
///
/// The replacement is always a complete, validly compressed loose object, or an
/// empty file: either the wrong object stored under the name (a different type
/// or different content, so the hash no longer matches) or nothing at all.
/// Arbitrary bytes are deliberately not written: libgit2 1.9.x loops forever on
/// a zlib stream that ends early, and a truncated stream cannot be told from a
/// complete one without inflating it (libgit2/libgit2#7342, fixed after 1.9.7
/// and in no stable release yet). Remove this restriction, and the `#[ignore]`d
/// regression test that documents the hang, when the pinned libgit2 has the fix.
fn corrupt_loose(s: &Scaffold, data: &[u8]) {
    let (&which, rest) = data.split_first().unwrap_or((&0, &[]));
    let objects = [s.base, s.head, s.base_tree, s.blobs[usize::from(which) % 3]];
    let id = objects[usize::from(which >> 4) % objects.len()];
    let target = loose_path(s.dir.path(), id);
    let (&shape, payload) = rest.split_first().unwrap_or((&0, &[]));
    let kind = match shape % 4 {
        0 => ObjectType::Blob,
        1 => ObjectType::Tree,
        2 => ObjectType::Commit,
        _ => {
            overwrite(&target, &[]);
            return;
        }
    };
    let scratch = tempfile::tempdir().expect("temporary directory");
    let other = Repository::init_bare(scratch.path()).expect("init");
    let Ok(written) = other.odb().expect("odb").write(kind, payload) else {
        return;
    };
    if let Ok(bytes) = fs::read(loose_path(scratch.path(), written)) {
        overwrite(&target, &bytes);
    }
}

fn corrupt_pack(s: &Scaffold, data: &[u8]) {
    let pack_dir = s.dir.path().join("objects").join("pack");
    fs::create_dir_all(&pack_dir).expect("pack directory");
    // `PackBuilder::write` leaks a callback box in git2 0.21 (src/packbuilder.rs, `write`),
    // which LeakSanitizer reports on every run; building in memory and indexing avoids it.
    {
        let mut builder = s.repo.packbuilder().expect("packbuilder");
        builder.insert_commit(s.head).expect("insert head");
        let mut pack = git2::Buf::new();
        builder.write_buf(&mut pack).expect("pack bytes");
        let mut indexer = git2::Indexer::new(None, &pack_dir, 0o644, false).expect("indexer");
        indexer.write_all(&pack).expect("index pack");
        indexer.commit().expect("commit pack");
    }
    for entry in fs::read_dir(s.dir.path().join("objects"))
        .expect("objects")
        .flatten()
    {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.len() == 2 && entry.path().is_dir() {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
    let (&which, rest) = data.split_first().unwrap_or((&0, &[]));
    let (&shape, rest) = rest.split_first().unwrap_or((&0, &[]));
    let mut files: Vec<PathBuf> = fs::read_dir(&pack_dir)
        .expect("pack directory")
        .flatten()
        .map(|e| e.path())
        .collect();
    files.sort();
    let Some(target) = files.get(usize::from(which) % files.len().max(1)) else {
        return;
    };
    let mut bytes = fs::read(target).unwrap_or_default();
    let at = if bytes.is_empty() {
        0
    } else {
        (usize::from(shape) * 257 + rest.len()) % bytes.len()
    };
    match shape % 4 {
        0 => bytes.truncate(at),
        1 => {
            let end = (at + rest.len()).min(bytes.len());
            bytes[at..end].copy_from_slice(&rest[..end - at]);
        }
        2 => {
            bytes.splice(at..at, rest.iter().copied());
        }
        _ => bytes = rest.to_vec(),
    }
    overwrite(target, &bytes);
}

/// Builds a hostile repository of `variant` from `data` and acquires it twice.
///
/// Panics only if the acquisition layer does, or if two runs differ.
pub fn exercise_variant(variant: Variant, data: &[u8]) {
    let data = data.get(..MAX_INPUT_BYTES).unwrap_or(data);
    let s = scaffold();
    let odb = s.repo.odb().expect("odb");
    let head = match variant {
        Variant::RawTree => odb
            .write(ObjectType::Tree, data)
            .map_or(s.head, |tree| head_with_tree(&s, tree)),
        Variant::RawCommit => odb.write(ObjectType::Commit, data).unwrap_or(s.head),
        Variant::TreeEntries => odb
            .write(ObjectType::Tree, &tree_from(&s, data))
            .map_or(s.head, |tree| head_with_tree(&s, tree)),
        Variant::CorruptLoose => {
            corrupt_loose(&s, data);
            s.head
        }
        Variant::CorruptPack => {
            corrupt_pack(&s, data);
            s.head
        }
    };
    drop(odb);
    let (base, head) = (s.base.to_string(), head.to_string());
    let first = acquire(s.dir.path(), &base, &head, &options());
    let second = acquire(s.dir.path(), &base, &head, &options());
    assert_eq!(first, second, "acquisition must be deterministic");
}

/// The first byte selects the [`Variant`]; the rest is the payload.
pub fn exercise(data: &[u8]) {
    let (selector, rest) = data.split_first().unwrap_or((&0, &[]));
    exercise_variant(Variant::of(*selector), rest);
}

/// Well-formed starting points for mutation, one or more per variant.
#[must_use]
pub fn seeds() -> Vec<Vec<u8>> {
    let id = Oid::from_bytes(&[7; 20]).expect("20 bytes");
    let tree = tree_bytes(&[
        (b"100644", b"a.txt", id),
        (b"100755", b"run.sh", id),
        (b"40000", b"dir", id),
        (b"160000", b"sub", id),
    ]);
    let commit = commit_bytes(id, Some(id), "message");
    let with = |variant: Variant, payload: &[u8]| {
        let mut input = vec![variant.selector()];
        input.extend_from_slice(payload);
        input
    };
    vec![
        with(Variant::RawTree, &tree),
        with(Variant::RawCommit, &commit),
        with(
            Variant::TreeEntries,
            &[0x00, b'a', b'.', b't', 0x08, b'b', 0x10, b'c', 0x18, b'd'],
        ),
        with(Variant::CorruptLoose, &[0, 0, b'x']),
        with(Variant::CorruptLoose, &[0x10, 1, b'x']),
        with(Variant::CorruptPack, &[0, 1, b'P', b'A', b'C', b'K']),
        with(Variant::CorruptPack, &[1, 1, 0xff, 0x74, 0x4f, 0x63]),
        with(Variant::CorruptPack, &[0, 0]),
    ]
}
