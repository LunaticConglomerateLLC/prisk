//! Entry points that feed untrusted bytes to the code that parses them.
//!
//! Each [`Target`] takes arbitrary bytes and must return normally: no panic, no
//! stack overflow, no unbounded allocation. The same entry points are used by
//! the bounded smoke tests in `tests/robustness.rs` and by the coverage-guided
//! fuzz targets in `fuzz/`.
//!
//! Passing is evidence about the inputs tried, not a proof of safety.

use prisk_core::assess::assess;
use prisk_core::changeset::{
    encode_path, is_binary, Blob, ChangeSet, ChangedFile, ContextFile, DiffParams, Side,
};
use prisk_core::detect::lockpair::{
    config_candidates, ecosystem_of, lock_candidates, pairing, Content, Touched, Tree,
};
use prisk_core::detect::manifest::{delta, format_of, Format};
use prisk_core::limits::{Budget, Limits};
use prisk_core::model::Status;
use prisk_core::pack::{extract, lang_of, Lang};
use prisk_core::roles::{classify, language_of};
use prisk_core::text::{untrusted, untrusted_bounded};

/// The largest input any entry point is given. Larger inputs are truncated, so
/// a fuzzer cannot turn a robustness check into a memory test of its own.
pub const MAX_INPUT_BYTES: usize = 64 * 1024;

/// Limits applied to every run: small enough that exhausting them is routine.
#[must_use]
pub fn tight_limits() -> Limits {
    Limits {
        max_file_bytes: 32 * 1024,
        max_total_bytes: 128 * 1024,
        max_node_visits: 100_000,
        max_facts: 1_000,
        max_paths: 16,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Tree-sitter extraction for each supported language.
    Source,
    /// Dependency parsing for each manifest format, on both sides of a change.
    Manifest,
    /// Workspace declarations and path handling in the lockfile pairing.
    Pairing,
    /// Path encoding, classification and diagnostic text rendering.
    Paths,
    /// The whole assessment of a changeset built from the input.
    Assess,
}

impl Target {
    pub const ALL: [Target; 5] = [
        Target::Source,
        Target::Manifest,
        Target::Pairing,
        Target::Paths,
        Target::Assess,
    ];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Target::Source => "source",
            Target::Manifest => "manifest",
            Target::Pairing => "pairing",
            Target::Paths => "paths",
            Target::Assess => "assess",
        }
    }
}

/// Runs `target` on `data`, truncated to [`MAX_INPUT_BYTES`].
pub fn exercise(target: Target, data: &[u8]) {
    let data = data.get(..MAX_INPUT_BYTES).unwrap_or(data);
    match target {
        Target::Source => source(data),
        Target::Manifest => manifest(data),
        Target::Pairing => workspace_pairing(data),
        Target::Paths => paths(data),
        Target::Assess => whole_assessment(data),
    }
}

/// Splits off the first byte as a selector.
fn selector(data: &[u8]) -> (usize, &[u8]) {
    match data.split_first() {
        Some((first, rest)) => (usize::from(*first), rest),
        None => (0, data),
    }
}

/// Splits `data` into two parts at a position derived from its first two bytes.
fn halves(data: &[u8]) -> (&[u8], &[u8]) {
    let (at, rest) = selector(data);
    let at = at.checked_rem(rest.len().saturating_add(1)).unwrap_or(0);
    rest.split_at_checked(at).unwrap_or((rest, &[]))
}

fn pick<'a>(options: &[&'a str], index: usize) -> &'a str {
    options
        .get(index.checked_rem(options.len()).unwrap_or(0))
        .copied()
        .unwrap_or("")
}

fn source(data: &[u8]) {
    let (index, src) = selector(data);
    let lang = match index % 4 {
        0 => Lang::TypeScript,
        1 => Lang::Tsx,
        2 => Lang::JavaScript,
        _ => Lang::Python,
    };
    let mut budget = Budget::new(&tight_limits());
    let first = extract(lang, src, true, &mut budget);
    let mut again = Budget::new(&tight_limits());
    let second = extract(lang, src, true, &mut again);
    assert_eq!(
        format!("{first:?}"),
        format!("{second:?}"),
        "extraction must be deterministic"
    );
}

fn manifest(data: &[u8]) {
    let (index, rest) = selector(data);
    let format = match index % 3 {
        0 => Format::PackageJson,
        1 => Format::Pyproject,
        _ => Format::Requirements,
    };
    let (before, after) = halves(rest);
    let first = delta(format, Some(before), Some(after));
    let second = delta(format, Some(before), Some(after));
    assert_eq!(first, second, "delta must be deterministic");
    let _ = delta(format, None, Some(after));
    let _ = delta(format, Some(before), None);
}

fn workspace_pairing(data: &[u8]) {
    let (index, rest) = selector(data);
    let (pnpm, package) = halves(rest);
    let manifest = pick(
        &[
            "package.json",
            "a/package.json",
            "packages/a/b/package.json",
            "x/y/z/w/package.json",
            "pyproject.toml",
            "crates/a/Cargo.toml",
        ],
        index,
    );
    let locks = [
        "package-lock.json",
        "pnpm-lock.yaml",
        "yarn.lock",
        "uv.lock",
        "Cargo.lock",
    ];
    let mut files: Vec<(String, Content<'_>)> = Vec::new();
    for dir in ["", "a", "packages", "packages/a", "crates"] {
        for lock in locks {
            files.push((join(dir, lock), Content::Unreadable));
        }
        files.push((join(dir, "pnpm-workspace.yaml"), Content::Bytes(pnpm)));
        files.push((join(dir, "package.json"), Content::Bytes(package)));
    }
    let tree = Tree::new(
        files
            .iter()
            .map(|(path, content)| (path.as_str(), *content)),
    );
    for deps_changed in [None, Some(false), Some(true)] {
        let touched = [Touched {
            path: manifest,
            deps_changed,
        }];
        let first = pairing(&touched, &tree);
        let second = pairing(&touched, &tree);
        assert_eq!(first, second, "pairing must be deterministic");
    }
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

fn paths(data: &[u8]) {
    let encoded = encode_path(data);
    let _ = classify(&encoded.text);
    let _ = language_of(&encoded.text);
    let _ = lang_of(&encoded.text);
    let _ = format_of(&encoded.text);
    let _ = ecosystem_of(&encoded.text);
    let _ = lock_candidates(&encoded.text);
    let _ = config_candidates(&encoded.text);
    let _ = is_binary(data);
    let text = String::from_utf8_lossy(data);
    let quoted = untrusted(&text);
    assert!(
        !quoted.chars().any(char::is_control),
        "rendered text must not contain control characters"
    );
    let _ = untrusted_bounded(&text);
}

fn whole_assessment(data: &[u8]) {
    let (index, rest) = selector(data);
    let path = pick(
        &[
            "src/a.ts",
            "src/a.tsx",
            "a.js",
            "a.py",
            "package.json",
            "pkg/package.json",
            "pyproject.toml",
            "requirements.txt",
            "tests/a.test.js",
            "tests/test_a.py",
            ".github/workflows/ci.yml",
            "Dockerfile",
            "package-lock.json",
            "a.lua",
        ],
        index,
    );
    let (old, new) = halves(rest);
    let file = |status, old: Side, new: Side| ChangedFile {
        path: path.as_bytes().to_vec(),
        old_path: None,
        status,
        old,
        new,
        stats: None,
    };
    let bytes = |content: &[u8]| Side::File(Blob::Bytes(content.to_vec()));
    let files = vec![file(Status::Modified, bytes(old), bytes(new))];
    let context = vec![
        ContextFile {
            path: b"package.json".to_vec(),
            content: Some(Blob::Bytes(old.to_vec())),
        },
        ContextFile {
            path: b"pnpm-workspace.yaml".to_vec(),
            content: Some(Blob::Bytes(new.to_vec())),
        },
        ContextFile {
            path: b"pnpm-lock.yaml".to_vec(),
            content: None,
        },
    ];
    let set = |files: Vec<ChangedFile>, context: Vec<ContextFile>| {
        let id = "0123456789abcdef0123456789abcdef01234567".to_owned();
        ChangeSet {
            base: id.clone(),
            head: id.clone(),
            merge_base: id,
            diff: DiffParams {
                rename_similarity: 50,
                copies: true,
                rename_limit: 1000,
                rename_detection_complete: true,
            },
            files,
            context,
        }
    };
    let limits = tight_limits();
    let first = assess(set(files.clone(), context.clone()), &limits, "0.0.0");
    let second = assess(set(files, context), &limits, "0.0.0");
    match (first, second) {
        (Ok(a), Ok(b)) => {
            assert_eq!(a.ledger.len(), 1, "every changed path is accounted for");
            assert_eq!(
                a.to_canonical_bytes(),
                b.to_canonical_bytes(),
                "an assessment must be deterministic"
            );
        }
        (a, b) => assert_eq!(a, b),
    }
}

fn tagged(selector: u8, parts: &[&[u8]]) -> Vec<u8> {
    let mut out = vec![selector];
    for part in parts {
        out.extend_from_slice(part);
    }
    out
}

/// Well-formed inputs that reach deep into each target. Mutations start here.
#[must_use]
pub fn seeds(target: Target) -> Vec<Vec<u8>> {
    let js = b"export function add(a, b) { return a + b; }\nexport { x as y } from './m';\nclass C { m() {} }\n".as_slice();
    let ts = b"export interface I { a: number }\nexport const f = <T,>(x: T): T => x;\nexport * from './all';\n".as_slice();
    let py = b"import os\n__all__ = ['f']\nclass C:\n    def m(self):\n        assert 1 == 1\ndef f(a, *b, **c): return a\n".as_slice();
    let package = br#"{"dependencies":{"a":"1.0.0"},"devDependencies":{"b":"^2"},"scripts":{"postinstall":"node x.js"},"workspaces":["packages/*","!packages/legacy"]}"#.as_slice();
    let package_next =
        br#"{"dependencies":{"a":"1.1.0","c":"*"},"scripts":{"prepare":"x"}}"#.as_slice();
    let pyproject = b"[project]\ndependencies = [\"requests>=2\"]\n[tool.poetry.dependencies]\nflask = \"^3\"\n".as_slice();
    let requirements =
        b"requests==2.0\n-r other.txt\nflask>=1 ; python_version > '3'\n# comment\n".as_slice();
    let pnpm = b"packages:\n  - 'packages/*'\n  - '!**/test/**'\n  - \"apps/**\"\n".as_slice();
    match target {
        Target::Source => vec![
            tagged(0, &[ts]),
            tagged(1, &[b"export const A = () => <div>{1}</div>;\n"]),
            tagged(2, &[js]),
            tagged(3, &[py]),
            tagged(
                2,
                &[b"describe('x', () => { it.skip('y', () => { expect(1).toBe(1); }); });\n"],
            ),
            tagged(3, &[b"@pytest.mark.skip\ndef test_a():\n    assert True\n"]),
        ],
        Target::Manifest => vec![
            tagged(0, &[&[0], package, package_next]),
            tagged(1, &[&[0], pyproject, pyproject]),
            tagged(2, &[&[0], requirements, requirements]),
        ],
        Target::Pairing => vec![
            tagged(1, &[&[0], pnpm, package]),
            tagged(2, &[&[0], pnpm, package]),
            tagged(3, &[&[0], b"packages:\n  - 'a/[bc]'\n", package]),
            tagged(0, &[&[0], b"", package]),
        ],
        Target::Paths => vec![
            b"src/lib/a.ts".to_vec(),
            b"requirements/dev.txt".to_vec(),
            b".github/workflows/ci.yml".to_vec(),
            b"a\xff\xfe/b\x00c\n\x1b[2Jd\xe2\x80\xaee.js".to_vec(),
        ],
        Target::Assess => vec![
            tagged(0, &[&[0], ts, ts]),
            tagged(2, &[&[10], js, js]),
            tagged(3, &[&[20], py, py]),
            tagged(4, &[&[0], package, package_next]),
            tagged(5, &[&[0], package, package_next]),
            tagged(6, &[&[0], pyproject, pyproject]),
            tagged(
                8,
                &[
                    &[10],
                    b"test('a', () => { expect(1).toBe(1); });\n",
                    b"test.skip('a', () => {});\n",
                ],
            ),
        ],
    }
}

/// Inputs built to exhaust stacks, node counts or patience rather than to look
/// like real files. Each is within [`MAX_INPUT_BYTES`].
#[must_use]
pub fn bombs() -> Vec<Vec<u8>> {
    let cap = MAX_INPUT_BYTES;
    let repeat = |unit: &str, times: usize| unit.repeat(times).into_bytes();
    let nested = |open: &str, close: &str, depth: usize| {
        format!("{}{}", open.repeat(depth), close.repeat(depth)).into_bytes()
    };
    vec![
        repeat("(", cap),
        repeat("[", cap),
        repeat("{", cap),
        nested("(", ")", cap / 2),
        nested("[", "]", cap / 2),
        nested("{\"a\":", "}", cap / 8),
        nested("x = [", "]", cap / 8),
        nested("f(", ")", cap / 4),
        repeat("a=1;", cap / 4),
        repeat("export const a = 1;\n", cap / 20),
        repeat("def f(): pass\n", cap / 14),
        repeat("class A:\n    def m(self): pass\n", cap / 32),
        repeat("if x:\n ", 3000),
        repeat("\t", cap),
        repeat("\0", cap),
        repeat("\u{feff}", cap / 3),
        vec![0xff; cap],
        repeat("\"", cap),
        repeat("'''", cap / 3),
        repeat("`${", cap / 3),
        repeat("/*", cap / 2),
        repeat("<a>", cap / 3),
        repeat("dependency==1\n", cap / 14),
        repeat("**/", cap / 3),
        repeat("*a", cap / 2),
        repeat("a/", cap / 2),
        repeat("[\"a\",", cap / 5),
        repeat("{\"workspaces\":[", cap / 15),
    ]
}

/// A small deterministic generator for mutations. Not for anything else.
#[derive(Debug, Clone)]
pub struct Mutator {
    state: u64,
}

const TOKENS: &[&[u8]] = &[
    b"{",
    b"}",
    b"[",
    b"]",
    b"(",
    b")",
    b"\"",
    b"'",
    b"\\",
    b"`",
    b"${",
    b"**",
    b"*",
    b"?",
    b"!",
    b"/",
    b"..",
    b"export ",
    b"import ",
    b"from ",
    b"def ",
    b"class ",
    b"async ",
    b"lambda",
    b"\n",
    b"\r\n",
    b"\t",
    b"    ",
    b"\0",
    b"\xff",
    b"\xc0\x80",
    b"\xe2\x80\xae",
    b"\xef\xbb\xbf",
    b"@",
    b"#",
    b"//",
    b"/*",
    b"*/",
    b"'''",
    b"<",
    b">",
    b"=>",
    b",",
    b";",
    b":",
    b"==",
    b"-r ",
];

impl Mutator {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Mutator {
            state: seed ^ 0x9e37_79b9_7f4a_7c15,
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, bound: usize) -> usize {
        let bound = u64::try_from(bound.max(1)).unwrap_or(1);
        usize::try_from(self.next_u64() % bound).unwrap_or(0)
    }

    /// Returns `input` with between one and four random edits applied, never
    /// longer than [`MAX_INPUT_BYTES`].
    pub fn mutate(&mut self, input: &[u8]) -> Vec<u8> {
        let mut out = input.to_vec();
        for _ in 0..=self.below(4) {
            let len = out.len();
            let at = self.below(len + 1);
            match self.below(6) {
                0 => {
                    if let Some(byte) = out.get_mut(at) {
                        *byte ^= 1 << self.below(8);
                    }
                }
                1 => {
                    let token = TOKENS.get(self.below(TOKENS.len())).copied().unwrap_or(b"");
                    out.splice(at..at, token.iter().copied());
                }
                2 => {
                    let end = (at + self.below(32)).min(len);
                    out.drain(at..end);
                }
                3 => {
                    let end = (at + 1 + self.below(64)).min(len);
                    let chunk: Vec<u8> = out.get(at..end).unwrap_or(&[]).to_vec();
                    let times = 1 + self.below(200);
                    out.splice(at..at, chunk.repeat(times));
                }
                4 => out.truncate(at),
                _ => {
                    let byte = u8::try_from(self.next_u64() & 0xff).unwrap_or(0);
                    out.insert(at, byte);
                }
            }
            out.truncate(MAX_INPUT_BYTES);
        }
        out
    }
}
