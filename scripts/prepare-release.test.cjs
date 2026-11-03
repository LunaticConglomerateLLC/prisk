const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const test = require('node:test');
const { prepare } = require('./prepare-release.cjs');

function fixture(changelog) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'prisk-release-'));
  fs.writeFileSync(path.join(dir, 'Cargo.toml'),
    '[workspace.package]\nversion = "0.0.0"\nprisk-engine = { path = "crates/prisk-engine", version = "0.0.0" }\n');
  fs.writeFileSync(path.join(dir, 'Cargo.lock'),
    '[[package]]\nname = "prisk"\nversion = "0.0.0"\n\n[[package]]\nname = "prisk-engine"\nversion = "0.0.0"\n');
  fs.writeFileSync(path.join(dir, 'CHANGELOG.md'), changelog);
  return dir;
}

async function inFixture(dir, callback) {
  const previous = process.cwd();
  try {
    process.chdir(dir);
    return await callback();
  } finally {
    process.chdir(previous);
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

test('prepares workspace versions and moves curated unreleased entries', async () => {
  const dir = fixture('# Changelog\n\n## [Unreleased]\n\n### Added\n\n- first feature\n');
  await inFixture(dir, async () => {
    await prepare({}, { nextRelease: { version: '0.1.0', notes: 'Generated notes' } });
    assert.match(fs.readFileSync('Cargo.toml', 'utf8'), /version = "0\.1\.0"/);
    assert.equal((fs.readFileSync('Cargo.lock', 'utf8').match(/version = "0\.1\.0"/g) || []).length, 2);
    assert.match(fs.readFileSync('CHANGELOG.md', 'utf8'),
      /## \[Unreleased\]\n\n## \[0\.1\.0\]\n\n### Added\n\n- first feature/);
    assert.doesNotMatch(fs.readFileSync('CHANGELOG.md', 'utf8'), /Generated notes/);
  });
});

test('uses generated notes when unreleased is empty and keeps older releases', async () => {
  const dir = fixture('# Changelog\n\n## [Unreleased]\n\n## [0.1.0]\n\nOlder notes\n');
  await inFixture(dir, async () => {
    await prepare({}, { nextRelease: { version: '0.2.0', notes: 'New notes' } });
    assert.match(fs.readFileSync('CHANGELOG.md', 'utf8'),
      /## \[Unreleased\]\n\n## \[0\.2\.0\]\n\nNew notes\n\n## \[0\.1\.0\]\n\nOlder notes/);
  });
});

test('rejects prerelease versions before modifying files', async () => {
  const dir = fixture('## [Unreleased]\n');
  await inFixture(dir, async () => {
    await assert.rejects(prepare({}, { nextRelease: { version: '0.2.0-rc.1' } }), /Unsupported release version/);
    assert.match(fs.readFileSync('Cargo.toml', 'utf8'), /version = "0\.0\.0"/);
  });
});

test('preserves changelog link references below the new release section', async () => {
  const dir = fixture('## [Unreleased]\n\n- change\n\n[Unreleased]: https://example.invalid/commits/main\n');
  await inFixture(dir, async () => {
    await prepare({}, { nextRelease: { version: '0.1.0', notes: 'Notes' } });
    assert.match(fs.readFileSync('CHANGELOG.md', 'utf8'),
      /## \[0\.1\.0\]\n\n- change\n\n\[Unreleased\]:/);
  });
});
