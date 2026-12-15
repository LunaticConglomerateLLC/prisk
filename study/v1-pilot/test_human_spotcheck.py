import contextlib
import csv
import io
import json
import os
import shutil
import tempfile
import unittest

import human_spotcheck as hs


def files(n):
    return [{"repo": "o/r", "pr": i, "path": f"p{i}.py"} for i in range(n)]


class SelectTests(unittest.TestCase):
    def test_selection_is_deterministic_and_order_independent(self):
        a = hs.select(files(100), 20)
        b = hs.select(list(reversed(files(100))), 20)
        self.assertEqual([hs.key_of(r) for r in a], [hs.key_of(r) for r in b])
        self.assertEqual(len(a), 20)

    def test_selection_is_twenty_percent_of_the_holdout_sample(self):
        sample = hs.read("role_audit_holdout_sample.json")["files"]
        self.assertEqual(len(hs.select(sample)) * 5, len(sample))

    def test_sheet_rows_do_not_leak_classifications(self):
        sample = hs.read("role_audit_holdout_sample.json")["files"]
        for row in hs.select(sample):
            self.assertEqual(set(row), {"repo", "pr", "path"})


class LabelTests(unittest.TestCase):
    sheet = [{"id": "a"}, {"id": "b"}]

    def test_accepts_complete_valid_labels_case_insensitively(self):
        got = hs.load_labels(self.sheet, [{"id": "a", "role": " Docs "}, {"id": "b", "role": "code"}])
        self.assertEqual(got, {"a": "docs", "b": "code"})

    def test_rejects_missing_empty_unknown_and_extra(self):
        with self.assertRaises(ValueError):
            hs.load_labels(self.sheet, [{"id": "a", "role": "docs"}])
        with self.assertRaises(ValueError):
            hs.load_labels(self.sheet, [{"id": "a", "role": ""}, {"id": "b", "role": "code"}])
        with self.assertRaises(ValueError):
            hs.load_labels(self.sheet, [{"id": "a", "role": "doc"}, {"id": "b", "role": "code"}])
        with self.assertRaises(ValueError):
            hs.load_labels(self.sheet, [{"id": "a", "role": "docs"}, {"id": "b", "role": "code"}, {"id": "c", "role": "code"}])


class AgreementTests(unittest.TestCase):
    def test_counts_agreement_and_bounds(self):
        r = hs.agreement({"a": "x", "b": "y"}, {"a": "x", "b": "z"}, ["a", "b"])
        self.assertEqual((r["n"], r["agree"]), (2, 1))
        self.assertLess(r["wilson95_lower_permille"], 500)
        self.assertGreater(r["wilson95_upper_permille"], 500)


class WorkDir(unittest.TestCase):
    """A scratch copy of the data the scorer reads, so the real data is never touched."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.original = hs.DATA
        hs.DATA = os.path.join(self.tmp, "data")
        os.makedirs(hs.DATA)
        for name in ("role_audit_holdout_sample.json", "role_audit_holdout_prisk.json", "role_audit_holdout_adjudication.json"):
            shutil.copy(os.path.join(self.original, name), hs.DATA)
        self.addCleanup(setattr, hs, "DATA", self.original)

    def run_quietly(self, fn, *args):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = fn(*args)
        return code, out.getvalue(), err.getvalue()

    def results(self):
        with open(os.path.join(hs.DATA, hs.RESULTS)) as handle:
            return json.load(handle)

    def rows(self, name):
        with open(os.path.join(hs.DATA, name), newline="") as handle:
            return list(csv.DictReader(handle))

    def write_labels(self, name, role_of, **extra):
        rows = self.rows(hs.SHEET)
        with open(name, "w", newline="") as handle:
            out = csv.DictWriter(handle, fieldnames=hs.SHEET_COLUMNS, lineterminator="\n")
            out.writeheader()
            for row in rows:
                row = dict(row, role=role_of(row["id"]))
                row.update({k: v(row["id"]) for k, v in extra.items()})
                out.writerow(row)


class PackageTests(WorkDir):
    def test_package_is_blind_and_self_contained(self):
        out = os.path.join(self.tmp, "package")
        self.run_quietly(hs.write_package, out)
        self.assertEqual(sorted(os.listdir(out)), ["README.md", "SHA256SUMS", hs.SHEET])
        rows = self.rows(hs.SHEET)
        self.assertEqual(len(rows), hs.SPOT_SIZE)
        for row in rows:
            self.assertEqual(list(row), hs.SHEET_COLUMNS)
            self.assertEqual((row["role"], row["confidence"], row["note"]), ("", "", ""))
            self.assertEqual(row["pull_request_files_url"], f"https://github.com/{row['repo']}/pull/{row['pr']}/files")

    def test_no_classification_is_present_anywhere_in_the_package(self):
        out = os.path.join(self.tmp, "package")
        self.run_quietly(hs.write_package, out)
        prisk = hs.read("role_audit_holdout_prisk.json")
        model = hs.read("role_audit_holdout_adjudication.json")
        sheet = self.rows(hs.SHEET)
        for row in sheet:
            for classification in (prisk[row["id"]], model[row["id"]]):
                # A role word may appear as part of a path (docs/...); the classification
                # of this row must not be attached to it in any column but `role`, which is empty.
                self.assertNotIn(classification, [row["role"], row["confidence"], row["note"]])
        with open(os.path.join(out, "README.md")) as handle:
            text = handle.read()
        for row in sheet:
            self.assertNotIn(row["path"], text)

    def test_checksum_matches_the_sheet(self):
        out = os.path.join(self.tmp, "package")
        self.run_quietly(hs.write_package, out)
        with open(os.path.join(out, "SHA256SUMS")) as handle:
            digest, name = handle.read().split()
        with open(os.path.join(out, hs.SHEET), "rb") as handle:
            content = handle.read()
        self.assertEqual(name, hs.SHEET)
        self.assertEqual(digest, hs.hashlib.sha256(content).hexdigest())

    def test_selection_is_the_one_already_issued(self):
        issued = [r["id"] for r in self.rows_from(os.path.join(self.original, hs.SHEET))] if os.path.exists(os.path.join(self.original, hs.SHEET)) else None
        self.run_quietly(hs.write_sheet)
        if issued is not None:
            self.assertEqual([r["id"] for r in self.rows(hs.SHEET)], issued)

    @staticmethod
    def rows_from(path):
        with open(path, newline="") as handle:
            return list(csv.DictReader(handle))


class ScoreTests(WorkDir):
    def setUp(self):
        super().setUp()
        self.run_quietly(hs.write_sheet)
        self.labels = os.path.join(hs.DATA, hs.LABELS)
        self.prisk = hs.read("role_audit_holdout_prisk.json")

    def test_a_labeller_must_be_named(self):
        self.write_labels(self.labels, lambda k: "code")
        code, _, err = self.run_quietly(hs.score, [])
        self.assertEqual(code, 2)
        self.assertIn("--labeller", err)

    def test_missing_labels_are_refused_not_scored(self):
        code, _, err = self.run_quietly(hs.score, ["--labeller", "A"])
        self.assertEqual(code, 2)
        self.assertIn("has not been done", err)
        self.assertFalse(os.path.exists(os.path.join(hs.DATA, hs.RESULTS)))

    def test_incomplete_labels_are_refused(self):
        self.write_labels(self.labels, lambda k: "")
        code, _, err = self.run_quietly(hs.score, ["--labeller", "A"])
        self.assertEqual(code, 2)
        self.assertIn("invalid labels", err)

    def test_bad_confidence_is_refused(self):
        self.write_labels(self.labels, lambda k: "code", confidence=lambda k: "sure")
        code, _, err = self.run_quietly(hs.score, ["--labeller", "A"])
        self.assertEqual(code, 2)
        self.assertIn("confidence", err)

    def test_human_who_agrees_with_prisk_scores_full_and_logs_no_disagreement(self):
        self.write_labels(self.labels, lambda k: self.prisk[k])
        code, out, _ = self.run_quietly(hs.score, ["--labeller", "A"])
        self.assertEqual(code, 0, out)
        result = self.results()
        self.assertEqual(result["human_vs_prisk"]["agree"], hs.SPOT_SIZE)
        self.assertEqual(result["labeller"], "A")
        self.assertIn("not human-verified", result["status"])
        self.assertEqual(result["human_disagreements_with_prisk"], {})

    def test_disagreements_are_logged_with_the_human_label_unchanged(self):
        victim = self.rows(hs.SHEET)[0]["id"]
        other = "vendored" if self.prisk[victim] != "vendored" else "docs"
        self.write_labels(self.labels, lambda k: other if k == victim else self.prisk[k],
                          confidence=lambda k: "low" if k == victim else "high",
                          note=lambda k: "unsure" if k == victim else "")
        self.run_quietly(hs.score, ["--labeller", "A"])
        log = self.rows(hs.DISAGREEMENTS)
        self.assertIn(victim, [r["id"] for r in log])
        entry = next(r for r in log if r["id"] == victim)
        self.assertEqual((entry["human"], entry["confidence"], entry["note"], entry["resolution"]), (other, "low", "unsure", ""))
        result = self.results()
        self.assertIn(victim, result["labelled_low_confidence"])

    def test_second_labeller_reports_agreement_and_kappa(self):
        self.write_labels(self.labels, lambda k: self.prisk[k])
        second = os.path.join(self.tmp, "second.csv")
        self.write_labels(second, lambda k: self.prisk[k])
        self.run_quietly(hs.score, ["--labeller", "A", "--second", second, "--second-labeller", "B"])
        result = self.results()
        self.assertEqual(result["human_vs_second_labeller"]["agree"], hs.SPOT_SIZE)
        self.assertEqual(result["second_labeller"], "B")

    def test_second_labeller_needs_a_name(self):
        self.write_labels(self.labels, lambda k: self.prisk[k])
        code, _, err = self.run_quietly(hs.score, ["--labeller", "A", "--second", self.labels])
        self.assertEqual(code, 2)

    def test_kappa_of_identical_and_opposed_labels(self):
        keys = ["a", "b", "c", "d"]
        same = {"a": "code", "b": "docs", "c": "test", "d": "code"}
        self.assertEqual(hs.cohen_kappa(same, same, keys), 1.0)
        flipped = {"a": "docs", "b": "code", "c": "code", "d": "test"}
        self.assertLess(hs.cohen_kappa(same, flipped, keys), 0)
        constant = {k: "code" for k in keys}
        self.assertIsNone(hs.cohen_kappa(constant, constant, keys))


if __name__ == "__main__":
    unittest.main()
