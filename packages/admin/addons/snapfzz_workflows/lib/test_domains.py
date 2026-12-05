"""Run with: python3 -m unittest discover -s packages/admin/addons/snapfzz_workflows/lib -p "test_*.py"."""
import datetime
import unittest

import domains


class ParseDomainTest(unittest.TestCase):
    def test_empty(self):
        self.assertEqual(domains.parse_domain(""), [])
        self.assertEqual(domains.parse_domain("  []  "), [])

    def test_valid_terms(self):
        text = "[('status', '=', 'past_due'), ('last_call_at', '=', False), ('plan', 'in', ['lite', 'pro'])]"
        result = domains.parse_domain(text)
        self.assertEqual(len(result), 3)
        self.assertEqual(result[0], ("status", "=", "past_due"))
        self.assertEqual(result[2], ("plan", "in", ["lite", "pro"]))

    def test_dotted_path_and_logic(self):
        result = domains.parse_domain("['|', ('lead_id.stage_id.name', '=', 'New signup'), ('active_keys', '=', 0)]")
        self.assertEqual(result[0], "|")

    def test_rejects_non_list(self):
        for text in ["{'a': 1}", "('a', '=', 1)", "'abc'", "42", "None"]:
            with self.assertRaises(domains.DomainError, msg=text):
                domains.parse_domain(text)

    def test_rejects_code(self):
        for text in [
            "__import__('os').system('id')",
            "[('a', '=', __import__('os'))]",
            "[('a', '=', 1 + 1)]",
            "[('a', '=', open('/etc/passwd'))]",
            "[x for x in range(3)]",
            "[('a', '=', lambda: 1)]",
        ]:
            with self.assertRaises(domains.DomainError, msg=text):
                domains.parse_domain(text)

    def test_rejects_bad_terms(self):
        for text in [
            "[('a', '=')]",
            "[('a', '=', 1, 2)]",
            "[(1, '=', 1)]",
            "[('a b', '=', 1)]",
            "[('a;drop', '=', 1)]",
            "[('A', '=', 1)]",
            "[('a', 'child_of', 1)]",
            "[('a', '=', {'x': 1})]",
            "[('a', '=', [[1]])]",
            "[('a', '=', b'x')]",
            "[('a', '=', 1j)]",
            "['^', ('a', '=', 1)]",
            "[('a', '=', 1), '|']",
        ]:
            with self.assertRaises(domains.DomainError, msg=text):
                domains.parse_domain(text)

    def test_rejects_non_text(self):
        with self.assertRaises(domains.DomainError):
            domains.parse_domain(None)
        with self.assertRaises(domains.DomainError):
            domains.parse_domain([("a", "=", 1)])

    def test_rejects_long_input(self):
        with self.assertRaises(domains.DomainError):
            domains.parse_domain("[" + "('a', '=', 1)," * 400 + "]")
        with self.assertRaises(domains.DomainError):
            domains.parse_domain("[('a', '=', '%s')]" % ("x" * 300))
        with self.assertRaises(domains.DomainError):
            domains.parse_domain("[" + "('a','=',1)," * 31 + "]")

    def test_rejects_deep_nesting(self):
        with self.assertRaises(domains.DomainError):
            domains.parse_domain("[" * 500 + "]" * 500)


class ResolvePlaceholdersTest(unittest.TestCase):
    now = datetime.datetime(2026, 12, 5, 12, 0, 0)

    def test_days_ago(self):
        result = domains.resolve_placeholders([("d", "<", "@days_ago:3")], self.now)
        self.assertEqual(result, [("d", "<", "2026-12-02 12:00:00")])

    def test_days_ahead_and_logic_kept(self):
        result = domains.resolve_placeholders(["|", ("d", ">", "@days_ahead:1"), ("x", "=", "plain")], self.now)
        self.assertEqual(result, ["|", ("d", ">", "2026-12-06 12:00:00"), ("x", "=", "plain")])

    def test_unknown_placeholder_untouched(self):
        result = domains.resolve_placeholders([("d", "=", "@weeks_ago:1")], self.now)
        self.assertEqual(result, [("d", "=", "@weeks_ago:1")])

    def test_input_not_mutated(self):
        source = [("d", "<", "@days_ago:1")]
        domains.resolve_placeholders(source, self.now)
        self.assertEqual(source, [("d", "<", "@days_ago:1")])


if __name__ == "__main__":
    unittest.main()
