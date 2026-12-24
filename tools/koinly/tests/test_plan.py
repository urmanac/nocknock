import unittest

from synthetic import (FEES, ME, POOL, ROUTER, SETTINGS, SOL_OTHER, SOL_POOL, ZERO_ADDRESS, Account,
                       deposit, exchange, export, fee, full, got, h, out, plan, sol, tx, v4)


def by_id(made):
    return {x["id"]: x for x in made["items"]}


def assets(refs):
    return [r["koinly"].get("Sent Currency") or r["koinly"]["Received Currency"] for r in refs]


class Merges(unittest.TestCase):
    def setUp(self):
        self.made = full().plan(**SETTINGS)
        self.items = by_id(self.made)

    def test_two_assets(self):
        item = self.items["merge:" + h(1)]
        self.assertEqual(assets(item["action"]["select"]), [v4(900001), "USDC", "NOCK"])
        self.assertEqual(assets(item["leave_alone"]), ["UNI-V4-POSM#900001", "ETH"])
        self.assertTrue(all(r["reason"] for r in item["leave_alone"]))
        self.assertEqual(item["expect"], {
            "position": v4(900001), "position_cost_usd": "150.00", "sold_share": "1.000000",
            "position_gain_today_usd": "160.00", "position_gain_after_usd": "10.00",
            "gain_change_usd": "-150.00"})
        self.assertEqual(item["date_utc"], "2026-07-02 15:00:00 UTC")
        self.assertEqual(item["date_people"], "Jul 2, 2026, 11:00 AM EDT")
        self.assertGreaterEqual(len(item["assumptions"]), 2)

    def test_one_asset(self):
        item = self.items["merge:" + h(2)]
        self.assertEqual((item["shape"], item["expect"]["position_gain_after_usd"]), ("deposit_1", "1.00"))
        self.assertIn("plain exchange", " ".join(item["assumptions"]))

    def test_solana_exit(self):
        item = self.items["merge:" + sol(1)]
        self.assertEqual(assets(item["action"]["select"]), [SOL_POOL, "AAA", "BBB"])
        self.assertEqual({r["koinly"]["Tag"] for r in item["leave_alone"]}, {"Reward", "Fee refund", "Cost"})
        e = item["expect"]
        self.assertEqual((e["proceeds_usd"], e["position_gain_today_usd"], e["position_gain_after_usd"]),
                         ("90.00", "-95.00", "-5.00"))

    def test_solana_deposit(self):
        a = Account().add(got(2, sol(2), "5", SOL_OTHER), out(2, sol(2), "1.00", "SOL", "80.00", "81.00"),
                          out(2, sol(2), "9.00", "AAA", "7.00", "6.00"),
                          out(2, sol(2), "0.002", "SOL", "0.16", "0.16", tag="Other fee"))
        item, = a.plan()["items"]
        self.assertEqual((item["shape"], item["expect"]["position_cost_usd"]), ("deposit_2", "87.00"))
        # Nothing of it is sold, so no gain moves yet.
        self.assertEqual((item["expect"]["sold_share"], item["expect"]["gain_change_usd"]), ("0.000000", "0.00"))

    def test_part_sold(self):
        a = Account().add(*deposit(2, 900001, h(1)))
        a.add(exchange(5, h(3), "0.50", v4(900001), "", "4,000.00", "NOCK", "40.00"))
        a.sold(5, 2, v4(900001), "0.50", "0.0", "40.00")
        item, = a.plan()["items"]
        self.assertEqual((item["expect"]["sold_share"], item["expect"]["position_gain_after_usd"]),
                         ("0.250000", "2.50"))

    def test_small_change_that_came_back_is_left_out(self):
        a = Account().add(*deposit(2, 900001, h(1)), got(2, h(1), "0.0001", "ETH", "0.30"))
        item, = a.plan()["items"]
        self.assertIn("came back", item["leave_alone"][-1]["reason"])
        self.assertEqual(item["expect"]["position_cost_usd"], "150.00")

    def test_two_merges_on_one_position(self):
        a = Account().add(*deposit(2, 900001, h(1)))
        a.add(*[r for r in deposit(3, 900001, h(2)) if "POSM" not in r["Received Currency"]])
        a.add(exchange(5, h(3), "4.00", v4(900001), "", "31,000.00", "NOCK", "310.00"))
        a.sold(5, 2, v4(900001), "2.00", "0.0", "155.00").sold(5, 3, v4(900001), "2.00", "0.0", "155.00")
        for item in a.plan()["items"]:
            self.assertEqual(item["expect"]["position_gain_after_usd"], "160.00")
            self.assertEqual(item["expect"]["position_gain_after_all_usd"], "10.00")

    def test_order_and_merged_by_hand(self):
        made = full().plan(already_merged=[h(1).upper().replace("0X", "0x")], **SETTINGS)
        first = made["items"][0]
        self.assertEqual((first["id"], first["state"]), ("merge:" + h(1), "merged_by_you_awaiting_check"))
        self.assertEqual([x["group"] for x in made["items"]],
                         ["merge"] * 3 + ["reward"] * 2 + ["fee_claim", "fake"])
        self.assertTrue(made["items"][1]["notes"])
        # Its shape has been tried, so nothing asks to try it first.
        self.assertFalse(first["notes"])

    def test_a_merged_hash_the_plan_does_not_know_is_named(self):
        self.assertEqual(full().plan(already_merged=[h(77)])["already_merged_not_in_this_plan"], [h(77)])

    def test_what_koinly_grouped_itself_is_no_item(self):
        a = Account().add(got(2, h(1), "2.00", v4(900001), "150.00", tag="Liquidity in"),
                          out(2, h(1), "150.00", "USDC", "150.00", "150.00", tag="Liquidity in"))
        made = a.plan()
        self.assertEqual((made["items"], made["needs_a_person"]), ([], []))


class Refusals(unittest.TestCase):
    """Each near miss is named with its reason, and never planned."""

    def refused(self, rows, reason, kind="merge", sold=(), **settings):
        a = Account().add(*rows)
        for s in sold:
            a.sold(*s)
        made = a.plan(**settings)
        self.assertEqual(made["items"], [])
        self.assertEqual([p["kind"] for p in made["needs_a_person"]], [kind])
        self.assertIn(reason, " ".join(made["needs_a_person"][0]["reasons"]))
        return made["needs_a_person"][0]

    def test_three_assets(self):
        p = self.refused(deposit(2, 900001, h(1)) + [out(2, h(1), "0.01", "ETH", "30.00", "30.00")],
                         "3 untagged assets going out")
        self.assertEqual(p["gain_effect_if_merged_usd"], "0.00")

    def test_no_asset(self):
        self.refused([got(2, h(1), "2.00", v4(900001)), fee(2, h(1))], "0 untagged assets")

    def test_two_position_tokens(self):
        self.refused(deposit(2, 900001, h(1)) + [got(2, h(1), "1.00", v4(900002))], "2 position tokens")

    def test_same_asset_twice(self):
        self.refused(deposit(2, 900001, h(1), nock=None) + [out(2, h(1), "1.00", "USDC", "1.00", "1.00")],
                     "same asset is there twice")

    def test_asset_without_cost(self):
        self.refused([got(2, h(1), "2.00", v4(900001)), out(2, h(1), "5.00", "USDC", "", "5.00")],
                     "no cost or no value for the USDC")

    def test_asset_without_value(self):
        self.refused([got(2, h(1), "2.00", v4(900001)), out(2, h(1), "5.00", "NOCK", "5.00", "0.0")],
                     "no cost or no value for the NOCK")

    def test_much_comes_back(self):
        self.refused(deposit(2, 900001, h(1)) + [got(2, h(1), "0.01", "ETH", "20.00")], "not small change")

    def test_something_without_value_comes_back(self):
        self.refused(deposit(2, 900001, h(1)) + [got(2, h(1), "9,999", "FREE-COIN")], "not small change")

    def test_unknown_tag(self):
        self.refused(deposit(2, 900001, h(1)) + [out(2, h(1), "1.00", "DAI", "1.00", "1.00", tag="Gift")],
                     "does not cover")

    def test_two_wallets(self):
        self.refused(deposit(2, 900001, h(1), nock=None)
                     + [out(2, h(1), "5.00", "DAI", "5.00", "5.00", wallet="Other")], "more than one wallet")

    def test_two_times(self):
        self.refused(deposit(2, 900001, h(1), nock=None) + [
            out(2, h(1), "5.00", "DAI", "5.00", "5.00", when="2026-07-02 15:00:09 UTC")], "different times")

    def test_nft_of_another_position(self):
        rows = [r for r in deposit(2, 900001, h(1)) if "POSM" not in r["Received Currency"]]
        self.refused(rows + [got(2, h(1), "1", "UNI-V4-POSM#900002", src=ZERO_ADDRESS)], "another number")

    def test_two_deposits_in_one_minute(self):
        a = Account().add(*deposit(2, 900001, h(1)), *deposit(2, 900001, h(2)))
        made = a.plan()
        self.assertEqual((made["items"], len(made["needs_a_person"])), ([], 2))
        self.assertIn("same minute", " ".join(made["needs_a_person"][0]["reasons"]))

    def test_solana_asset_not_in_the_pool(self):
        self.refused([got(2, sol(1), "5", SOL_POOL), out(2, sol(1), "9.00", "AAA", "7.00", "6.00"),
                      out(2, sol(1), "0.20", "SOL", "18.00", "18.00")], "account rent")

    def test_exit_of_a_token_without_cost(self):
        p = self.refused([got(7, sol(1), "900.00", "AAA", "70.00"), out(7, sol(1), "5", SOL_POOL, "", "0.0"),
                          out(7, sol(1), "0.1", "SOL", "0.01", "0.01", tag="Cost")], "deposit has to be put right")
        self.assertEqual(p["gain_effect_if_merged_usd"], "70.00")

    def test_other_pool_share(self):
        self.refused([got(2, h(1), "5", "UNI-V3-POS-900009-LIQUIDITY"),
                      out(2, h(1), "9.00", "USDC", "9.00", "9.00")], "a kind this rule does not cover")

    def test_position_that_is_only_an_nft(self):
        self.refused([got(2, h(1), "1", "OTHER-CL-POS#900003"), out(2, h(1), "9.00", "USDC", "9.00", "9.00")],
                     "only an NFT", kind="pool")

    def test_pool_without_any_token(self):
        self.refused([out(2, h(1), "9.00", "USDC", "9.00", "9.00"), out(2, h(1), "9.00", "NOCK", "9.00", "9.00")],
                     "no position token", kind="pool")

    def close(self, day, n, src, prize=True, **more):
        """A pool exit in which only one asset came back, with or without its AERO."""
        rows = [got(day, h(n), "70.00", "NOCK", "7.00", src=src, **more), fee(day, h(n))]
        return rows + ([got(day, h(n), "10.00", "AERO", "4.00", src=ZERO_ADDRESS)] if prize else [])

    def test_one_asset_back_beside_a_reward(self):
        made = Account().add(*self.close(8, 5, POOL)).plan()
        self.assertEqual([x["id"] for x in made["items"]], ["reward:" + h(5)])
        p, = made["needs_a_person"]
        self.assertEqual((p["kind"], p["tx_hash"], p["gain_effect_if_merged_usd"]), ("pool", h(5), None))
        self.assertIn("beside a reward", p["reasons"][0])
        self.assertEqual(made["not_covered"]["single_untagged_rows"]["in"], {"count": 0, "value_usd": "0.00"})

    def test_one_asset_back_from_an_address_that_pays_out_pools(self):
        # The second one is older than what shows who the payer is, and the payer's letters differ in case.
        a = Account().add(*self.close(3, 6, POOL.upper().replace("0X", "0x"), prize=False))
        a.add(got(4, h(7), "9.00", "USDC", "9.00", src=POOL), got(4, h(7), "9.00", "NOCK", "9.00", src=POOL))
        made = a.plan()
        self.assertEqual([(p["kind"], p["tx_hash"]) for p in made["needs_a_person"]], [("pool", h(6)), ("pool", h(7))])
        self.assertIn("same address", made["needs_a_person"][0]["reasons"][0])

    def test_an_ordinary_single_row_stays_one(self):
        # A payment from elsewhere, something newly issued, and a gas payment beside pool rows.
        a = Account().add(*self.close(3, 6, ME, prize=False))
        a.add(got(4, h(7), "9.00", "USDC", "9.00", src=POOL), got(4, h(7), "1", "XYZ#1", src=ZERO_ADDRESS),
              out(4, h(7), "0.01", "USDC", "0.01", "0.01", dst=ROUTER))
        a.add(got(5, h(8), "9.00", "GIFT", "9.00", src=ZERO_ADDRESS))
        a.add(out(6, h(9), "0.01", "USDC", "0.01", "0.01", dst=ROUTER))
        made = a.plan()
        self.assertEqual([p["tx_hash"] for p in made["needs_a_person"]], [h(7)])
        self.assertEqual(made["not_covered"]["single_untagged_rows"], {
            "in": {"count": 2, "value_usd": "16.00"}, "out": {"count": 1, "value_usd": "0.01"}})

    def test_reward_without_a_value(self):
        self.refused([got(8, h(5), "10.00", "AERO", src=ZERO_ADDRESS), fee(8, h(5))], "no value for it",
                     kind="reward")

    def test_reward_from_an_address(self):
        self.refused([got(8, h(5), "10.00", "AERO", "4.00", src=POOL), fee(8, h(5))], "may be a transfer",
                     kind="reward")

    def test_reward_the_wallet_did_not_claim(self):
        self.refused([got(8, h(5), "10.00", "AERO", "4.00", src=ZERO_ADDRESS)], "no fee row", kind="reward")

    def test_fees_beside_a_position(self):
        self.refused([got(8, h(5), "10.00", "USDC", "10.00", src=FEES),
                      out(8, h(5), "1", "OTHER-CL-POS#900003", "", "0.0")], "not only fees", kind="fee_claim",
                     fee_claim_senders=[FEES])

    def fake(self, **change):
        row = {"amount": "77.00", "dst": "0xcdc" + "0" * 33 + "cdcd", "missing": True, **change}
        a = Account().add(out(12, h(9), "77.00", "USDC", "77.00", "77.00", dst=ROUTER), fee(12, h(9)))
        a.add(out(13, h(10), row["amount"], "USDC", "", "0.0", dst=row["dst"]))
        if row["missing"]:
            a.sold(13, 13, "USDC", row["amount"], "0.0", "0.0", "Missing cost basis")
        return a

    def test_fakes(self):
        self.assertEqual([x["group"] for x in self.fake().plan()["items"]], ["fake"])
        for change, reason in (({"amount": "78.00"}, "does not copy an amount"),
                               ({"dst": "0x" + "99" * 20}, "does not imitate"),
                               ({"dst": ROUTER}, "real transactions use"),
                               ({"missing": False}, "Missing cost basis")):
            made = self.fake(**change).plan()
            self.assertEqual(made["items"], [], change)
            self.assertIn(reason, " ".join(made["needs_a_person"][0]["reasons"]))

    def test_a_known_address_from_a_receipt(self):
        a = self.fake(dst="0x999" + "0" * 33 + "9999")
        self.assertEqual(a.plan()["items"], [])
        self.assertEqual(len(a.plan(known_addresses=["0x" + "99" * 20])["items"]), 1)


class Tags(unittest.TestCase):
    def setUp(self):
        self.items = by_id(full().plan(**SETTINGS))

    def test_reward_with_a_value_to_enter(self):
        item = self.items["reward:" + h(5)]
        self.assertEqual(item["action"]["select"][0]["enter_value_usd"], "3.50")
        self.assertEqual(item["expect"], {"income_added_usd": "3.50", "gain_change_usd": "-3.50"})

    def test_reward_koinly_has_a_value_for(self):
        item = self.items["reward:" + h(6)]
        self.assertIsNone(item["action"]["select"][0]["enter_value_usd"])
        self.assertEqual(item["expect"], {"income_added_usd": "4.00", "gain_change_usd": "0.00"})

    def test_reward_under_half_a_cent(self):
        a = Account().add(got(8, h(5), "0.001", "AERO", src=ZERO_ADDRESS), fee(8, h(5)))
        item, = a.plan(reward_values=[[h(5), "AERO", "0.0004"]])["items"]
        self.assertIsNone(item["action"]["select"][0]["enter_value_usd"])

    def test_fee_claim(self):
        item = self.items["fee_claim:" + h(8)]
        self.assertEqual(assets(item["action"]["select"]), ["NOCK", "USDC"])
        self.assertEqual(item["expect"]["income_added_usd"], "5.00")

    def test_no_fee_claim_unless_the_settings_name_the_payer(self):
        made = full().plan(reward_values=SETTINGS["reward_values"])
        self.assertNotIn("fee_claim:" + h(8), by_id(made))
        self.assertIn(h(8), [p["tx_hash"] for p in made["needs_a_person"]])


class Files(unittest.TestCase):
    def test_wrong_zone_stops(self):
        with self.assertRaisesRegex(export.ExportError, "time zone"):
            full().plan(time_zone="Asia/Tokyo")

    def test_unknown_setting_stops(self):
        with self.assertRaisesRegex(export.ExportError, "does not know"):
            plan.Settings({"already_merge": []})

    def test_a_fee_claim_not_in_the_export_stops(self):
        with self.assertRaisesRegex(export.ExportError, "not in the export"):
            full().plan(fee_claim_transactions=[h(99)])

    def test_same_input_same_plan(self):
        a, b = full().plan(**SETTINGS), full().plan(**SETTINGS)
        self.assertEqual(a, b)
        self.assertNotEqual(a["plan_id"], full().plan()["plan_id"])

    def test_bad_numbers_stop(self):
        for text in ("NaN", "Infinity", "12 apples"):
            with self.assertRaises(export.ExportError):
                export.num(text)
        self.assertIsNone(export.num(" "))

    def test_a_transaction_with_no_hash_is_not_planned(self):
        a = Account().add(tx(2, "crypto_deposit", "", got=("5", v4(900001))),
                          out(2, "", "9.00", "USDC", "9.00", "9.00"))
        self.assertEqual(a.plan()["items"], [])


if __name__ == "__main__":
    unittest.main()
