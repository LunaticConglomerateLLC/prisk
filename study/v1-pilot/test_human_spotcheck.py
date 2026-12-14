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


if __name__ == "__main__":
    unittest.main()
