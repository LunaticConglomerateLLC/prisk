// Keep the published Rust version, lockfile and curated changelog in sync with
// the semantic-release tag. This plugin only runs on trusted main after CI.
const fs = require('node:fs');

function replaceExactlyOnce(file, pattern, replacement) {
  const contents = fs.readFileSync(file, 'utf8');
  const matches = [...contents.matchAll(new RegExp(pattern.source, 'gm'))];
  if (matches.length !== 1) {
    throw new Error(`${file}: expected one version entry, found ${matches.length}`);
  }
  fs.writeFileSync(file, contents.replace(pattern, replacement));
}

async function prepare(_config, { nextRelease }) {
  const version = nextRelease.version;
  if (!/^\d+\.\d+\.\d+$/.test(version)) {
    throw new Error(`Unsupported release version: ${version}`);
  }

  const manifest = fs.readFileSync('Cargo.toml', 'utf8');
  const oldVersion = manifest.match(/^version = "(\d+\.\d+\.\d+)"$/m)?.[1];
  if (!oldVersion) throw new Error('Cargo.toml: missing workspace version');
  replaceExactlyOnce('Cargo.toml', /^version = "\d+\.\d+\.\d+"$/m, `version = "${version}"`);
  replaceExactlyOnce('Cargo.toml', /^prisk-engine = \{ path = "crates\/prisk-engine", version = "\d+\.\d+\.\d+" \}$/m,
    `prisk-engine = { path = "crates/prisk-engine", version = "${version}" }`);
  for (const name of ['prisk', 'prisk-engine']) {
    replaceExactlyOnce('Cargo.lock', new RegExp(`^(name = "${name}"\\nversion = ")${oldVersion.replaceAll('.', '\\.')}"`, 'm'),
      `$1${version}"`);
  }

  const changelog = fs.readFileSync('CHANGELOG.md', 'utf8');
  const marker = '## [Unreleased]\n';
  if (changelog.split(marker).length !== 2) throw new Error('CHANGELOG.md: expected one Unreleased section');
  const start = changelog.indexOf(marker) + marker.length;
  const nextVersion = changelog.indexOf('\n## [', start);
  const references = changelog.indexOf('\n[Unreleased]:', start);
  const end = [nextVersion, references].filter((position) => position !== -1)
    .reduce((first, position) => Math.min(first, position), changelog.length);
  const existing = changelog.slice(start, end).trim();
  const notes = existing || nextRelease.notes.trim();
  fs.writeFileSync('CHANGELOG.md', changelog.slice(0, start) +
    `\n## [${version}]\n\n${notes}\n` + changelog.slice(end));
}

module.exports = { prepare };
