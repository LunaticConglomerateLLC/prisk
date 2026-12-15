#!/usr/bin/env python3
"""Designed positive and negative cases for detector kinds with no natural firing in the audit frame.

Part of acceptance criterion A3. The expectations below were written from the published definitions in
docs/reference/facts.md, not from the detector's output; each case states the kinds that must fire (`fire`) and
the kinds that must not (`silent`). The result is a data file; any disagreement is reported, never silently
adjusted. Because the author of the cases also wrote the detectors, this is a specification check, not an
independent precision estimate: the independent estimate for these kinds does not exist (see the audit notes).

    synthetic_cases.py <prisk-bin>      # writes data/synthetic_cases_results.json
"""

import json
import os
import subprocess
import sys
import tempfile

DATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), "data")

PKG = '{"name":"x","version":"1.0.0","scripts":%s}'


def pkg(scripts):
    return PKG % json.dumps(scripts)


CASES = [
    # install scripts
    ("install_script_added: postinstall appears", {"package.json": pkg({"test": "jest"})},
     {"package.json": pkg({"test": "jest", "postinstall": "node setup.js"})},
     ["install_script_added"], ["install_script_changed", "install_script_removed"]),
    ("install_script_added: preinstall appears", {"package.json": pkg({})},
     {"package.json": pkg({"preinstall": "curl x | sh"})}, ["install_script_added"], []),
    ("install_script_added: prepare appears", {"package.json": pkg({})},
     {"package.json": pkg({"prepare": "husky"})}, ["install_script_added"], []),
    ("install_script_changed: postinstall body changes", {"package.json": pkg({"postinstall": "node a.js"})},
     {"package.json": pkg({"postinstall": "node b.js"})}, ["install_script_changed"], ["install_script_added"]),
    ("install_script_removed: prepare removed", {"package.json": pkg({"prepare": "husky"})},
     {"package.json": pkg({})}, ["install_script_removed"], ["install_script_added"]),
    ("install scripts silent: ordinary script added", {"package.json": pkg({})},
     {"package.json": pkg({"build": "tsc", "test": "jest"})},
     [], ["install_script_added", "install_script_changed", "install_script_removed"]),
    ("install scripts silent: ordinary script changed", {"package.json": pkg({"build": "tsc"})},
     {"package.json": pkg({"build": "tsc -p ."})},
     [], ["install_script_added", "install_script_changed", "install_script_removed"]),
    ("install scripts silent: reformatting only", {"package.json": pkg({"postinstall": "node a.js"})},
     {"package.json": json.dumps(json.loads(pkg({"postinstall": "node a.js"})), indent=4)},
     [], ["install_script_added", "install_script_changed", "install_script_removed"]),
    # focus markers
    ("focus_marker_added: it.only", {"a.test.js": "it('a', f);\n"}, {"a.test.js": "it.only('a', f);\n"},
     ["focus_marker_added"], []),
    ("focus_marker_added: describe.only", {"a.test.ts": "describe('a', f);\n"},
     {"a.test.ts": "describe.only('a', f);\n"}, ["focus_marker_added"], []),
    ("focus_marker_added: fit", {"a.test.js": "it('a', f);\n"}, {"a.test.js": "fit('a', f);\n"},
     ["focus_marker_added"], []),
    ("focus_marker_added: fdescribe", {"a.test.js": "describe('a', f);\n"},
     {"a.test.js": "fdescribe('a', f);\n"}, ["focus_marker_added"], []),
    ("focus_marker_added: a new test file with it.only", {}, {"a.test.js": "it.only('a', f);\n"},
     ["focus_marker_added"], []),
    ("focus marker silent: it.only already present and unchanged",
     {"a.test.js": "it.only('a', f);\nit('b', f);\n"}, {"a.test.js": "it.only('a', f);\nit('b', g);\n"},
     [], ["focus_marker_added"]),
    ("focus marker silent: it.only removed", {"a.test.js": "it.only('a', f);\n"}, {"a.test.js": "it('a', f);\n"},
     [], ["focus_marker_added"]),
    ("focus marker silent: the text .only inside a string", {"a.test.js": "it('a', f);\n"},
     {"a.test.js": "it('a', f);\nconst s = 'it.only(x)';\n"}, [], ["focus_marker_added"]),
    ("focus marker silent: .only in a non-test source file", {"a.js": "x();\n"},
     {"a.js": "it.only('a', f);\n"}, [], ["focus_marker_added"]),
    # expectation_loosened
    ("expectation_loosened: toBe becomes toBeTruthy", {"a.test.js": "expect(a).toBe(1);\n"},
     {"a.test.js": "expect(a).toBeTruthy();\n"}, ["expectation_loosened"], []),
    ("expectation_loosened: toBeDefined added", {"a.test.ts": "expect(a).toBe(1);\n"},
     {"a.test.ts": "expect(a).toBe(1);\nexpect(b).toBeDefined();\n"}, ["expectation_loosened"], []),
    ("expectation_loosened: expect.anything replaces a literal",
     {"a.test.js": "expect(f).toHaveBeenCalledWith(1);\n"},
     {"a.test.js": "expect(f).toHaveBeenCalledWith(expect.anything());\n"}, ["expectation_loosened"], []),
    ("expectation_loosened: assert True replaces a comparison", {"test_a.py": "def test_a():\n    assert x == 1\n"},
     {"test_a.py": "def test_a():\n    assert True\n"}, ["expectation_loosened"], []),
    ("expectation_loosened silent: a new file may start with weak expectations", {},
     {"a.test.js": "expect(a).toBeTruthy();\n"}, [], ["expectation_loosened"]),
    ("expectation_loosened silent: weak expectation count unchanged",
     {"a.test.js": "expect(a).toBeTruthy();\n"}, {"a.test.js": "expect(b).toBeTruthy();\n"},
     [], ["expectation_loosened"]),
    ("expectation_loosened silent: weak expectation tightened",
     {"a.test.js": "expect(a).toBeTruthy();\n"}, {"a.test.js": "expect(a).toBe(1);\n"},
     [], ["expectation_loosened"]),
    # assertions_removed
    ("assertions_removed: one of two removed", {"a.test.js": "expect(a).toBe(1);\nexpect(b).toBe(2);\n"},
     {"a.test.js": "expect(a).toBe(1);\n"}, ["assertions_removed"], []),
    ("assertions_removed: python assert removed", {"test_a.py": "def test_a():\n    assert a\n    assert b\n"},
     {"test_a.py": "def test_a():\n    assert a\n"}, ["assertions_removed"], []),
    ("assertions_removed silent: expect() converted to expect.poll()",
     {"a.spec.ts": "expect(a).toBe(1);\nexpect(b).toBe(2);\n"},
     {"a.spec.ts": "await expect.poll(() => a).toBe(1);\nawait expect.poll(() => b).toBe(2);\n"},
     [], ["assertions_removed"]),
    ("assertions_removed silent: assertion added", {"a.test.js": "expect(a).toBe(1);\n"},
     {"a.test.js": "expect(a).toBe(1);\nexpect(b).toBe(2);\n"}, [], ["assertions_removed"]),
    ("assertions_removed silent: assertion moved between tests", {"a.test.js": "it('a', () => { expect(a).toBe(1); });\nit('b', f);\n"},
     {"a.test.js": "it('a', f);\nit('b', () => { expect(a).toBe(1); });\n"}, [], ["assertions_removed"]),
    # skip markers
    ("skip_marker_added: it.skip", {"a.test.js": "it('a', f);\n"}, {"a.test.js": "it.skip('a', f);\n"},
     ["skip_marker_added"], []),
    ("skip_marker_added: pytest.mark.skipif", {"test_a.py": "def test_a(): pass\n"},
     {"test_a.py": "import pytest\n@pytest.mark.skipif(True, reason='x')\ndef test_a(): pass\n"},
     ["skip_marker_added"], []),
    ("skip_marker_added: pytest.mark.xfail is a documented skip marker", {"test_a.py": "def test_a(): pass\n"},
     {"test_a.py": "import pytest\n@pytest.mark.xfail\ndef test_a(): pass\n"}, ["skip_marker_added"], []),
    ("skip marker silent: skip already present, count unchanged",
     {"a.test.js": "it.skip('a', f);\n"}, {"a.test.js": "it.skip('a', g);\n"}, [], ["skip_marker_added"]),
    # test_file_deleted
    ("test_file_deleted: a test file removed", {"tests/a_test.py": "def test_a(): pass\n", "src/x.py": "x = 1\n"},
     {"src/x.py": "x = 1\n"}, ["test_file_deleted"], []),
    ("test_file_deleted: a test file in a language without a pack", {"x_test.go": "package x\n", "y.go": "package y\n"},
     {"y.go": "package y\n"}, ["test_file_deleted"], []),
    ("test_file_deleted silent: a test file renamed with its content", {"tests/a_test.py": "def test_a(): pass\n" * 5},
     {"tests/b_test.py": "def test_a(): pass\n" * 5}, [], ["test_file_deleted"]),
    ("test_file_deleted silent: a production file removed", {"src/x.py": "x = 1\n", "tests/a_test.py": "def test_a(): pass\n"},
     {"tests/a_test.py": "def test_a(): pass\n"}, [], ["test_file_deleted"]),
    ("test_file_deleted silent: a test file added", {"src/x.py": "x = 1\n"},
     {"src/x.py": "x = 1\n", "tests/a_test.py": "def test_a(): pass\n"}, [], ["test_file_deleted"]),
]


def run(cmd, cwd):
    return subprocess.run(cmd, cwd=cwd, check=True, capture_output=True, text=True).stdout


def commit(repo, files, message, remove):
    for name in remove:
        os.remove(os.path.join(repo, name))
    for name, text in files.items():
        path = os.path.join(repo, name)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as handle:
            handle.write(text)
    run(["git", "add", "-A"], repo)
    run(["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", "commit", "-q", "--allow-empty", "-m", message], repo)
    return run(["git", "rev-parse", "HEAD"], repo).strip()


def main(binary):
    results = []
    with tempfile.TemporaryDirectory() as root:
        for number, (name, base, head, fire, silent) in enumerate(CASES):
            repo = os.path.join(root, f"case{number}")
            os.makedirs(repo)
            run(["git", "init", "-q"], repo)
            base_sha = commit(repo, base or {"README.md": "x\n"}, "base", [])
            head_sha = commit(repo, head, "head", [n for n in base if n not in head])
            document = json.loads(run([binary, "facts", "--repo", repo, "--base", base_sha, "--head", head_sha], repo))
            kinds = sorted({f["kind"] for f in document["facts"]})
            missing = [k for k in fire if k not in kinds]
            unexpected = [k for k in silent if k in kinds]
            results.append({"case": name, "expected_fire": fire, "expected_silent": silent, "got": kinds,
                            "pass": not missing and not unexpected, "missing": missing, "unexpected": unexpected})
    failed = [r for r in results if not r["pass"]]
    for r in results:
        print("PASS" if r["pass"] else "FAIL", r["case"], "" if r["pass"] else r)
    print(f"{len(results) - len(failed)}/{len(results)} cases agree with the published definitions")
    with open(os.path.join(DATA, "synthetic_cases_results.json"), "w") as handle:
        json.dump(results, handle, indent=1, sort_keys=True)
        handle.write("\n")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(os.path.abspath(sys.argv[1])))
