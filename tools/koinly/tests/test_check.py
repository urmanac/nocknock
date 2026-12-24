import unittest
from decimal import Decimal

from synthetic import (ROUTER, SETTINGS, check, exchange, export, fee, full, got, h, merge, out, recost, run_check,
                       sol, v4)

STRANGER = "0x" + "77" * 20


class Check(unittest.TestCase):
    def setUp(self):
        self.account = full()
        self.plan = self.account.plan(**SETTINGS)
        self.rows = self.account.rows

    def check(self, rows):
        self.result = run_check(self.plan, rows)
        self.by = {x["id"]: x for x in self.result["items"]}
        return self.result

    def merged(self):
        """The first merge done right, and Koinly's recalculation of the sale that follows."""
        return recost(merge(self.rows, h(1)), v4(900001), h(3), "150.00")

    def expect(self, item, result, verdict):
        self.assertEqual(self.by[item]["result"], result, self.by[item])
        self.assertEqual(self.result["verdict"], verdict, self.result["not_explained"])

    def why(self):
        return " | ".join(r["why"] for r in self.result["not_explained"])


class Outcomes(Check):
    def test_nothing_done(self):
        r = self.check(self.rows)
        self.assertEqual({x["result"] for x in r["items"]}, {"not_done"})
        self.assertEqual((r["verdict"], r["not_explained"], r["recalculated"], r["new"]), ("as_expected", [], [], []))

    def test_merge_of_two_assets(self):
        r = self.check(self.merged())
        self.expect("merge:" + h(1), "done_as_expected", "as_expected")
        self.assertEqual(self.by["merge:" + h(1)]["numbers"]["gain on the position"],
                         {"expected_usd": "10.00", "found_usd": "10.00"})
        self.assertEqual(self.by["merge:" + h(2)]["result"], "not_done")
        self.assertEqual([k["tx_hash"] for k in r["recalculated"]], [h(3)])
        self.assertEqual(r["recalculated_by_asset"], [
            {"asset": v4(900001), "rows": 1, "cost_moved_usd": "150.00", "cost_explained_usd": "150.00",
             "adds_up": True}])

    def test_merged_rows_carry_the_address_of_the_transaction_itself(self):
        rows = self.merged()
        self.assertEqual({ROUTER}, {r["TxDest"] for r in rows if r["TxHash"] == h(1) and r["Tag"] == "Liquidity in"})
        self.check(rows)
        self.expect("merge:" + h(1), check.DONE, "as_expected")

    def test_merge_of_one_asset_becomes_an_exchange(self):
        self.check(recost(merge(self.rows, h(2)), v4(900002), h(4), "30.00"))
        self.expect("merge:" + h(2), "done_as_expected", "as_expected")

    def test_merge_of_an_exit(self):
        self.check(merge(self.rows, sol(1), "out"))
        self.expect("merge:" + sol(1), "done_as_expected", "as_expected")

    def test_merge_that_dropped_the_hash(self):
        rows = self.merged()
        for r in rows:
            if r["TxHash"] == h(1) and r["Tag"] == "Liquidity in":
                r["TxHash"] = ""
        self.check(rows)
        self.expect("merge:" + h(1), "done_as_expected", "as_expected")

    def test_a_merge_you_made_that_the_export_does_not_show(self):
        # The next check after a merge by hand: Koinly may still be working on it.
        self.plan = self.account.plan(already_merged=[h(1)], **SETTINGS)
        for rows in (self.rows, recost(merge(self.rows, h(2)), v4(900002), h(4), "30.00")):
            r = self.check(rows)
            self.expect("merge:" + h(1), "said_merged_not_shown", "stop_and_look")
            self.assertEqual((r["counts"]["said_merged_not_shown"], r["not_explained"]), (1, []))
        self.assertEqual(self.by["merge:" + h(2)]["result"], "done_as_expected")
        self.check(self.merged())
        self.expect("merge:" + h(1), "done_as_expected", "as_expected")

    def test_everything_done(self):
        rows = recost(self.merged(), v4(900002), h(4), "30.00")
        rows = merge(recost(merge(rows, h(2)), v4(900002), h(4), "30.00"), sol(1), "out")
        for r in rows:
            if r["TxHash"] in (h(5), h(6), h(8)) and r["Received Currency"]:
                r["Tag"] = "Reward"
            if r["TxHash"] == h(5) and r["Received Currency"]:
                r.update({"Received Cost Basis": "3.50", "Net Value (USD)": "3.50"})
        rows = [r for r in recost(rows, "AERO", h(7), "7.50") if r["TxHash"] != h(10)]
        r = self.check(rows)
        self.assertEqual({x["result"] for x in r["items"]}, {"done_as_expected"}, r["items"])
        self.assertEqual(r["verdict"], "as_expected", r["not_explained"])


class Different(Check):
    def differs(self, item, rows, what):
        self.check(rows)
        self.expect(item, "done_but_different", "stop_and_look")
        self.assertIn(what, " ".join(d["what"] for d in self.by[item]["differs"]))

    def test_wrong_cost(self):
        rows = self.merged()
        for r in rows:
            if r["Received Currency"] == v4(900001):
                r["Received Cost Basis"] = "120.00"
        self.differs("merge:" + h(1), rows, "cost of the position")
        self.assertIn({"what": "cost of the position", "expected": "$150.00", "found": "$120.00"},
                      self.by["merge:" + h(1)]["differs"])

    def test_the_fee_row_was_merged_too(self):
        rows = [r for r in self.merged() if not (r["TxHash"] == h(1) and r["Tag"] == "Cost")]
        self.differs("merge:" + h(1), rows, "a row to leave alone (ETH, Cost)")
        self.assertIn("this row is gone", self.why())

    def test_the_nft_was_merged_too(self):
        rows = [r for r in self.merged() if r["Received Currency"] != "UNI-V4-POSM#900001"]
        self.differs("merge:" + h(1), rows, "a row to leave alone (UNI-V4-POSM#900001)")

    def test_one_leg_was_forgotten(self):
        rows = [dict(r) for r in self.rows]
        for r in rows:
            if r["TxHash"] == h(1) and v4(900001) == r["Received Currency"]:
                r.update({"Tag": "Liquidity in", "Received Cost Basis": "100.00"})
            if r["TxHash"] == h(1) and r["Sent Currency"] == "USDC":
                r["Tag"] = "Liquidity in"
        self.differs("merge:" + h(1), recost(rows, v4(900001), h(3), "100.00"), "the NOCK row")

    def test_cost_typed_in_and_not_merged(self):
        rows = [dict(r) for r in self.rows]
        for r in rows:
            if r["Received Currency"] == v4(900001):
                r.update({"Received Cost Basis": "150.00", "Net Value (USD)": "150.00"})
        self.differs("merge:" + h(1), recost(rows, v4(900001), h(3), "150.00"), "the rows")

    def test_the_gain_did_not_follow(self):
        self.differs("merge:" + h(1), merge(self.rows, h(1)), "gain on the position")

    def on_merged(self, asset=None, **change):
        """The first merge done right, and then one more change on its rows."""
        rows = self.merged()
        for r in rows:
            if r["TxHash"] == h(1) and r["Tag"] == "Liquidity in" and asset in (
                    None, r["Sent Currency"], r["Received Currency"]):
                r.update(change)
        return rows

    def test_merged_with_another_tag(self):
        for tag in ("Lost", "Gift", "Liquidity out"):
            self.differs("merge:" + h(1), self.on_merged(Tag=tag), "Tag of the USDC row")
            self.assertIn({"what": "Tag of the USDC row", "expected": "blank or Liquidity in", "found": tag},
                          self.by["merge:" + h(1)]["differs"])
        rows = recost(merge(self.rows, h(2)), v4(900002), h(4), "30.00")
        for r in rows:
            if r["TxHash"] == h(2) and r["Type"] == "exchange":
                r["Tag"] = "Lost"
        self.differs("merge:" + h(2), rows, "Tag of the")
        rows = merge(self.rows, sol(1), "out")
        for r in rows:
            if r["Tag"] == "Liquidity out":
                r["Tag"] = "Liquidity in"
        self.differs("merge:" + sol(1), rows, "Tag of the AAA row")

    def test_merged_with_another_change_on_its_rows(self):
        for change, what in (
                ({"Fee Amount": "0.00001", "Fee Currency": "ETH"}, "Fee Amount"),
                ({"Fee Value (USD)": "0.50"}, "Fee Value (USD)"),
                ({"Type": "transfer"}, "Type of the USDC row"),
                ({"Date": "2026-07-02 16:00:00 UTC"}, "Date of the USDC row"),
                ({"Sending Wallet": "Another wallet"}, "Sending Wallet of the USDC row"),
                ({"Description": "typed by hand"}, "Description of the USDC row"),
                ({"TxDest": STRANGER}, "TxDest of the USDC row"),
                ({"TxSrc": STRANGER}, "TxSrc of the USDC row"),
                # The gain is still the value less the cost, so only the two amounts can show it.
                ({"Sent Cost Basis": "90.00", "Net Value (USD)": "90.00"}, "cost of what went in")):
            with self.subTest(what):
                self.differs("merge:" + h(1), self.on_merged("USDC", **change), what)

    def test_another_value_on_the_position_token(self):
        self.differs("merge:" + h(1), self.on_merged(v4(900001), **{"Net Value (USD)": "999.00"}),
                     "value on the position")
        # Koinly's own grouped deposits carry the value there. If a merge leaves it at zero, no harm.
        self.check(self.on_merged(v4(900001), **{"Net Value (USD)": "0.0"}))
        self.expect("merge:" + h(1), "done_as_expected", "as_expected")

    def test_exit_with_another_cost(self):
        rows = merge(self.rows, sol(1), "out")
        for r in rows:
            if r["Sent Currency"].startswith("LP-"):
                r.update({"Sent Cost Basis": "85.00", "Net Value (USD)": "80.00"})
        self.differs("merge:" + sol(1), rows, "cost of the position")

    def test_reward_with_another_change_on_its_row(self):
        for change, what in (({"Net Value (USD)": "9.00"}, "net value of the AERO"),
                             ({"Fee Value (USD)": "0.50"}, "the AERO row"),
                             ({"Gain (USD)": "3.00"}, "the AERO row")):
            with self.subTest(what):
                self.differs("reward:" + h(6), self.tagged(h(6), **change), what)

    def tagged(self, tx_hash, tag="Reward", only=None, **more):
        rows = [dict(r) for r in self.rows]
        for r in rows:
            if r["TxHash"] == tx_hash and r["Received Currency"] and only in (None, r["Received Currency"]):
                r.update({"Tag": tag, **more})
        return rows

    def test_reward_tagged_without_its_value(self):
        self.differs("reward:" + h(5), self.tagged(h(5)), "value of the AERO")

    def test_reward_with_another_value(self):
        rows = self.tagged(h(5), **{"Received Cost Basis": "35.00", "Net Value (USD)": "35.00"})
        self.differs("reward:" + h(5), recost(rows, "AERO", h(7), "39.00"), "value of the AERO")

    def test_reward_with_another_tag(self):
        self.differs("reward:" + h(6), self.tagged(h(6), "Airdrop"), "tag of the AERO")

    def test_half_a_fee_claim(self):
        self.differs("fee_claim:" + h(8), self.tagged(h(8), only="USDC"), "the NOCK row")

    def test_fake_changed_into_something_else(self):
        rows = [dict(r, Tag="Gift") if r["TxHash"] == h(10) else r for r in self.rows]
        self.differs("fake:" + h(10), rows, "the row")


class OtherRows(Check):
    """A wrong click cannot hide behind a right one."""

    def flagged(self, rows, why):
        self.check(rows)
        self.expect("merge:" + h(1), "done_as_expected", "stop_and_look")
        self.assertIn(why, self.why())

    def edit(self, tx_hash, asset, **change):
        rows = self.merged()
        for r in rows:
            if r["TxHash"] == tx_hash and asset in (r["Sent Currency"], r["Received Currency"]):
                r.update(change)
        return rows

    def test_wrong_tag(self):
        self.flagged(self.edit(h(11), "NOCK", Tag="Gift"), "Tag")

    def test_wrong_value(self):
        self.flagged(self.edit(h(9), "USDC", **{"Net Value (USD)": "70.00"}), "its value changed")

    def test_cost_moved_on_an_asset_no_item_touches(self):
        self.flagged(self.edit(h(7), "AERO", **{"Sent Cost Basis": "5.00", "Gain (USD)": "4.00"}),
                     "no done item touches AERO")

    def test_cost_moved_on_an_older_sale(self):
        self.account.add(out(1, h(12), "10.00", "NOCK", "1.00", "1.50"))
        self.plan = self.account.plan(**SETTINGS)
        self.flagged(self.edit(h(12), "NOCK", **{"Sent Cost Basis": "1.20", "Gain (USD)": "0.30"}), "older than")

    def test_gain_that_does_not_follow_from_its_cost(self):
        self.flagged(self.edit(h(11), "NOCK", **{"Gain (USD)": "9.00"}), "did not move by what its cost moved")

    def test_a_swap_whose_fee_is_not_in_its_gain(self):
        # Koinly adds a swap's network fee to its gain: value less cost is off by it, before and after.
        for r in self.account.rows:
            if r["TxHash"] == h(3):
                r["Gain (USD)"] = str(Decimal(r["Gain (USD)"]) + Decimal("0.03"))
        self.plan = self.account.plan(**SETTINGS)
        rows = self.merged()
        for r in rows:
            if r["TxHash"] == h(3):
                r["Gain (USD)"] = str(Decimal(r["Gain (USD)"]) + Decimal("0.03"))
        self.check(rows)
        self.expect("merge:" + h(1), check.DONE, "as_expected")

    def test_costs_that_do_not_add_up(self):
        # Each row alone looks like a recalculation. Together they are more than the merge explains.
        self.check(self.edit(h(11), "NOCK", **{"Sent Cost Basis": "2.00", "Gain (USD)": "7.00"}))
        self.expect("merge:" + h(1), "done_as_expected", "stop_and_look")
        self.assertEqual(self.result["not_explained"], [])
        self.assertIn(("NOCK", False), [(a["asset"], a["adds_up"]) for a in self.result["recalculated_by_asset"]])

    def test_row_gone(self):
        self.flagged([r for r in self.merged() if r["TxHash"] != h(11) or r["Tag"]], "this row is gone")

    def test_row_added_in_the_past(self):
        self.flagged(self.merged() + [got(4, h(50), "5.00", "USDC", "5.00")], "dated inside")

    def test_a_merge_nobody_planned(self):
        rows = merge(self.merged(), h(9))
        for r in rows:
            if r["TxHash"] == h(9) and r["Sent Currency"] == "USDC":
                r["Type"] = "exchange"
        self.flagged(rows, "Type")

    def test_marking_the_whole_currency_as_spam(self):
        self.check([r for r in self.rows if r["Sent Currency"] != "USDC"])
        self.expect("fake:" + h(10), "done_as_expected", "stop_and_look")
        self.assertIn("this row is gone", self.why())
        # The first merge used USDC, and its row went away with the rest.
        self.assertEqual(self.by["merge:" + h(1)]["result"], "done_but_different")

    def test_new_transactions_are_not_errors(self):
        r = self.check(self.merged() + [got(20, h(60), "5.00", "USDC", "5.00"), fee(20, h(60)),
                                        exchange(21, h(61), "9.00", "NOCK", "1.00", "2.00", "USDC", "2.00")])
        self.assertEqual((r["verdict"], len(r["new"])), ("as_expected", 3))

    def test_the_same_number_written_otherwise_is_no_change(self):
        self.check(self.edit(h(9), "USDC", **{"Net Value (USD)": "77.0", "Gain (USD)": "0"}))
        self.assertEqual((self.result["verdict"], self.result["not_explained"]), ("as_expected", []))

    def test_a_row_without_hash(self):
        self.account.add(got(1, "", "5.00", "XTZ", "5.00", tag="Reward"))
        self.plan = self.account.plan(**SETTINGS)
        rows = [dict(r, Tag="Gift") if r["Received Currency"] == "XTZ" else r for r in self.merged()]
        self.check(rows)
        self.assertEqual(self.result["verdict"], "stop_and_look")


class Files(Check):
    def test_older_export(self):
        with self.assertRaisesRegex(export.ExportError, "newer"):
            self.check([r for r in self.rows if r["Date"] < "2026-07-10"])

    def test_another_account(self):
        with self.assertRaisesRegex(export.ExportError, "another account"):
            self.check([dict(r, TxHash="0xother%d" % i) for i, r in enumerate(self.rows)])

    def test_not_a_plan(self):
        with self.assertRaisesRegex(export.ExportError, "not a plan"):
            check.Checker({"format": "something"}, self.account.transactions())


if __name__ == "__main__":
    unittest.main()
