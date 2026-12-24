"""The command, the two pages, and what they must never do."""

import json
import os
import re
import subprocess
import sys
import tempfile
import unittest

from synthetic import SETTINGS, Account, as_csv, deposit, export, full, got, h, merge, page, recost, run_check, v4

TOOL = os.path.join(os.path.dirname(os.path.realpath(__file__)), "..", "koinly.py")


class Pages(unittest.TestCase):
    def no_network(self, html):
        self.assertIn("default-src &#x27;none&#x27;", html)
        self.assertNotRegex(html, r"https?://|\bsrc=|@import|\burl\(|<link|<iframe|<img|fetch\(|XMLHttp|sendBeacon")
        self.assertLessEqual(len(re.findall("<script", html)), 1)
        self.assertIn("Nothing has been sent to Koinly", html)

    def test_plan_page(self):
        made = full().plan(already_merged=[h(1)], **SETTINGS)
        html = page.plan_page(made)
        self.no_network(html)
        self.assertEqual(re.findall('data-item="([^"]+)"', html), [x["id"] for x in made["items"] if x["state"] == "to_do"])
        for text in ("You already merged this one", "Needs a person", "enter the value $3.50", "Jul 2, 2026, 11:00 AM EDT"):
            self.assertIn(text, html)

    def test_check_page(self):
        account = full()
        made = account.plan(**SETTINGS)
        rows = recost(merge(account.rows, h(1)), v4(900001), h(3), "150.00")
        self.no_network(page.check_page(run_check(made, rows)))
        bad = page.check_page(run_check(made, merge(account.rows, h(1))))
        self.no_network(bad)
        self.assertIn("Stop and look", bad)

    def test_a_token_name_is_text_and_never_code(self):
        nasty = '"><script>alert(1)</script>'
        a = Account().add(*deposit(2, 900001, h(1)), got(2, h(1), "9", nasty))
        html = page.plan_page(a.plan())
        self.assertNotIn("<script>alert", html)
        self.assertIn("&lt;script&gt;alert(1)", html)


class Command(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = tmp.name
        a = full()
        self.rows = a.rows
        self.tx = self.save("tx.csv", as_csv(a.rows, export.TX_COLUMNS, "Transaction report 2026"))
        self.gains = self.save("gains.csv", as_csv(a.gains, list(a.gains[0]), "Capital gains report 2026"))
        self.settings = self.save("settings.json", json.dumps(SETTINGS))
        self.out = os.path.join(self.dir, "out")

    def save(self, name, text):
        path = os.path.join(self.dir, name)
        with open(path, "w", encoding="utf-8-sig" if name.endswith("csv") else "utf-8") as f:
            f.write(text)
        return path

    def run_tool(self, *args):
        return subprocess.run([sys.executable, "-I", TOOL, *args], capture_output=True, text=True)

    def plan(self, out=None):
        return self.run_tool("plan", "--transactions", self.tx, "--gains", self.gains,
                             "--settings", self.settings, "--out", out or self.out)

    def check(self, rows):
        newer = self.save("newer.csv", as_csv(rows, export.TX_COLUMNS, "Transaction report 2026"))
        return self.run_tool("check", "--plan", os.path.join(self.out, "plan.json"), "--transactions", newer,
                             "--out", self.out)

    def test_plan_then_check(self):
        with open(self.tx, "rb") as f:
            before = f.read()
        r = self.plan()
        self.assertEqual(r.returncode, 0, r.stderr)
        with open(self.tx, "rb") as f:
            self.assertEqual(f.read(), before)
        for name in ("plan.json", "plan.html"):
            self.assertEqual(os.stat(os.path.join(self.out, name)).st_mode & 0o777, 0o600)
        good = recost(merge(self.rows, h(1)), v4(900001), h(3), "150.00")
        self.assertEqual(self.check(good).returncode, 0)
        self.assertEqual(self.check(merge(self.rows, h(1))).returncode, 1)

    def test_results_never_land_in_a_checkout(self):
        os.makedirs(os.path.join(self.dir, "repo", ".git"))
        r = self.plan(os.path.join(self.dir, "repo", "deep", "out"))
        self.assertEqual(r.returncode, 2)
        self.assertIn("git checkout", r.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.dir, "repo", "deep")))

    def test_wrong_or_cut_file(self):
        self.tx, self.gains = self.gains, self.tx
        self.assertEqual(self.plan().returncode, 2)
        self.tx, self.gains = self.gains, self.tx
        with open(self.tx, encoding="utf-8-sig") as f:
            text = f.read()
        self.tx = self.save("cut.csv", text[:-60])
        r = self.plan()
        self.assertEqual(r.returncode, 2)
        self.assertIn("cut short", r.stderr)


if __name__ == "__main__":
    unittest.main()
