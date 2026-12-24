"""The rules: which rows to merge, tag or mark as fake, and which ones only a person can judge.

Every rule asks for an exact fit. A transaction that almost fits is listed under
"needs a person" with the reason, and is never planned.
"""

from __future__ import annotations

import hashlib
import json
import re
from collections import Counter
from datetime import timedelta
from decimal import Decimal

from .export import TX_COLUMNS, ZERO, ExportError, num, tx_key, usd

FORMAT = "nocknock-koinly-plan/1"
NOTICE = ("Nothing has been sent to Koinly. This is a list to review. "
          "Only you change anything there, and only what you have ticked.")

V4_TOKEN = re.compile(r"UNI-V4-POS-(\d+)-LIQUIDITY")
SOLANA_TOKEN = re.compile(r"LP-([A-Z0-9]+)-([A-Z0-9]+)-[A-Z0-9]{32,44}(?:-[A-Z0-9]+)+")
V4_NFT = re.compile(r"UNI-V4-POSM#(\d+)")
NFT = re.compile(r"[A-Z0-9/-]*POSM?#\d+")
# Any name that reads like a share of a pool, so that an unknown kind is reported.
POOL_NAME = re.compile(r"(?:UNI-V|LP-|[VS]AMM-).*|.*-LIQUIDITY")

LEAVE_TAGS = {
    "Cost": "the network fee; Koinly already counts it",
    "Reward": "already tagged Reward; it is income, not money placed in the pool",
    "Other fee": "already tagged Other fee",
    "Fee refund": "already tagged Fee refund",
}
DUST_USD = Decimal(1)
DUST_SHARE = Decimal("0.01")
ZERO_ADDRESS = "0x" + "0" * 40
HALF_CENT = Decimal("0.005")
COPY_WINDOW = timedelta(hours=48)
FITS_AT_LEAST = Decimal("0.9")


def is_position(asset):
    return bool(V4_TOKEN.fullmatch(asset) or SOLANA_TOKEN.fullmatch(asset))


def untagged(row):
    return not row["Tag"] and row["Type"] in ("crypto_deposit", "crypto_withdrawal")


def value(row):
    return num(row["Net Value (USD)"]) or ZERO


class Settings:
    """What the exports cannot say. It stays on this machine, next to the results."""

    KEYS = {"time_zone", "already_merged", "reward_assets", "fee_claim_senders",
            "fee_claim_transactions", "reward_values", "known_addresses"}

    def __init__(self, data=None):
        data = data or {}
        unknown = sorted(set(data) - self.KEYS)
        if unknown:
            raise ExportError("the settings have a key this tool does not know: %s"
                              % ", ".join(unknown))
        self.time_zone = data.get("time_zone", "America/New_York")
        self.already_merged = {tx_key(h) for h in data.get("already_merged", [])}
        self.reward_assets = set(data.get("reward_assets", ["AERO"]))
        self.fee_senders = {a.lower() for a in data.get("fee_claim_senders", [])}
        self.fee_transactions = {tx_key(h) for h in data.get("fee_claim_transactions", [])}
        # Addresses that receipts show in real transactions and Koinly's export does not.
        self.known_addresses = {a.lower() for a in data.get("known_addresses", [])}
        # {(hash, asset): dollars}, for rewards that Koinly has no price for.
        self.reward_values = {(tx_key(h), a): num(str(v))
                              for h, a, v in data.get("reward_values", [])}


class Planner:
    def __init__(self, transactions, gains, settings):
        self.tx = transactions
        self.gains = gains
        self.settings = settings
        if gains.fits(transactions) < FITS_AT_LEAST:
            raise ExportError(
                "fewer than 9 in 10 sales of the gains report are in the transaction history "
                "at the same minute in %s: wrong time zone, or two different accounts"
                % settings.time_zone)
        self.items = []
        self.person = []
        self.claimed = set()
        self.lots = Counter()
        self.received = {}
        for r, w in zip(self.tx.rows, self.tx.when):
            if r["Received Currency"]:
                key = (r["Received Currency"], gains.minute(w))
                self.lots[key] += 1
                self.received[key] = self.received.get(key, ZERO) + num(r["Received Amount"])

    # ---- helpers

    def ref(self, i, **more):
        """A row exactly as Koinly shows it, blanks left out, with its place in the export."""
        row = {c: self.tx.rows[i][c] for c in TX_COLUMNS if self.tx.rows[i][c]}
        return {"row": i, "koinly": row, **more}

    def sold_share(self, i):
        """How much of what row i brought in has been sold since, as a share from 0 to 1."""
        r = self.tx.rows[i]
        key = (r["Received Currency"], self.gains.minute(self.tx.when[i]))
        got = self.received[key]
        return min(self.gains.sold.get(key, ZERO) / got, Decimal(1)) if got else ZERO

    def entry(self, tx_hash, ix):
        when = min(self.tx.when[i] for i in ix)
        local = when.astimezone(self.gains.zone)
        return {
            "tx_hash": self.tx.rows[ix[0]]["TxHash"] or tx_hash,
            "date_utc": when.strftime("%Y-%m-%d %H:%M:%S UTC"),
            "date_local": local.strftime("%Y-%m-%d %H:%M:%S %Z"),
            "date_people": "%s %d, %d, %d:%s" % (local.strftime("%b"), local.day, local.year,
                                                 local.hour % 12 or 12, local.strftime("%M %p %Z")),
        }

    def refuse(self, kind, tx_hash, ix, reasons, effect=None):
        self.person.append({
            "id": "%s:%s" % (kind, tx_hash), "kind": kind, **self.entry(tx_hash, ix),
            "reasons": reasons, "rows": [self.ref(i) for i in ix],
            # What a merge of every untagged row would do. Never part of the totals.
            "gain_effect_if_merged_usd": None if effect is None else usd(effect),
        })

    # ---- merges

    def evidence(self):
        """How Koinly books the pool transactions it grouped by itself, in this same export."""
        seen = {"in": [0, 0], "out": [0, 0], "in_one": 0, "out_one": 0}
        for ix in self.tx.by_hash.values():
            rows = [self.tx.rows[i] for i in ix]
            for tag, side in (("Liquidity in", "in"), ("Liquidity out", "out")):
                tagged = [r for r in rows if r["Tag"] == tag]
                given = [r for r in tagged if r["Sent Currency"]]
                got = [r for r in tagged if r["Received Currency"]]
                if given and got:
                    seen[side][1] += 1
                    carried = got if side == "in" else given
                    source = given if side == "in" else got
                    column = "Received Cost Basis" if side == "in" else "Net Value (USD)"
                    a = sum((num(r[column]) or ZERO for r in carried), ZERO)
                    seen[side][0] += abs(a - sum(map(value, source))) <= Decimal("0.02")
            for r in rows:
                if r["Type"] == "exchange":
                    seen["in_one"] += is_position(r["Received Currency"])
                    seen["out_one"] += is_position(r["Sent Currency"])
        return seen

    def fit(self, ix, side):
        """The rows to merge and to leave, or the reasons why this is not an exact fit."""
        rows = self.tx.rows
        mine, other = (("Received", "Sent") if side == "in" else ("Sent", "Received"))
        # The money goes the other way from the position token.
        money_type = "crypto_withdrawal" if side == "in" else "crypto_deposit"
        reasons, leave = [], []
        token = [i for i in ix if is_position(rows[i][mine + " Currency"])]
        money, back = [], []
        for i in ix:
            r = rows[i]
            if i in token:
                continue
            nft = V4_NFT.fullmatch(r[mine + " Currency"])
            if r["Tag"] in LEAVE_TAGS:
                leave.append(self.ref(i, reason=LEAVE_TAGS[r["Tag"]]))
            elif not untagged(r):
                reasons.append("one row is '%s%s', which this rule does not cover"
                               % (r["Type"], ", " + r["Tag"] if r["Tag"] else ""))
            elif nft:
                ids = [V4_TOKEN.fullmatch(rows[t][mine + " Currency"]) for t in token]
                if not any(m and m.group(1) == nft.group(1) for m in ids):
                    reasons.append("the position NFT has another number than the position token")
                leave.append(self.ref(i, reason="the position's NFT (POSM). It is only the "
                                                "receipt; the POS token carries the money"))
            elif r["Type"] == money_type:
                money.append(i)
            else:
                back.append(i)

        if len(token) != 1:
            reasons.append("%d position tokens, where the rule needs exactly one" % len(token))
        if not 1 <= len(money) <= 2:
            reasons.append("%d untagged assets %s, where the rule needs one or two"
                           % (len(money), "going out" if side == "in" else "coming in"))
        names = [rows[i][other + " Currency"] for i in money]
        if len(set(names)) != len(names):
            reasons.append("the same asset is there twice")
        for i, name in zip(money, names):
            if num(rows[i][other + " Cost Basis"]) is None or value(rows[i]) <= 0:
                reasons.append("Koinly has no cost or no value for the %s row" % name)
            elif POOL_NAME.fullmatch(name) or NFT.fullmatch(name):
                reasons.append("%s is itself a share of a pool" % name)
        for i in token:
            pool = SOLANA_TOKEN.fullmatch(rows[i][mine + " Currency"])
            for name in names if pool else []:
                if name not in pool.groups():
                    reasons.append(
                        "%s is not one of the pool's two assets (%s and %s, by its name). It may "
                        "be account rent, which mostly comes back, and not money in the pool"
                        % (name, *pool.groups()))
        total = sum((value(rows[i]) for i in money), ZERO)
        for i in back:
            r = rows[i]
            name = r["Received Currency"] or r["Sent Currency"]
            worth = num(r["Net Value (USD)"])
            if side == "in" and worth and worth <= DUST_USD and worth <= total * DUST_SHARE:
                leave.append(self.ref(i, reason="a small amount that came back in the same "
                                                "transaction (change or fees), $%s" % usd(worth)))
            else:
                reasons.append("an untagged %s row goes the other way and is not small change" % name)
        if len({rows[i]["Sending Wallet"] or rows[i]["Receiving Wallet"] for i in ix}) != 1:
            reasons.append("the rows are in more than one wallet")
        if len({rows[i]["Date"] for i in ix}) != 1:
            reasons.append("the rows have different times")
        if any(not untagged(rows[i]) for i in token):
            reasons.append("the position token's row is already tagged")
        return token, money, leave, reasons, total

    def merges(self):
        seen = self.evidence()
        found = []
        for tx_hash, ix in self.tx.by_hash.items():
            rows = self.tx.rows
            came = [i for i in ix if is_position(rows[i]["Received Currency"])
                    and num(rows[i]["Received Cost Basis"]) is None]
            went = [i for i in ix if is_position(rows[i]["Sent Currency"]) and untagged(rows[i])]
            if came and went:
                self.refuse("merge", tx_hash, ix, ["position tokens go both ways"])
            elif came:
                found += self.deposit(tx_hash, ix, seen)
            elif went:
                found += self.exit(tx_hash, ix, seen)
            elif any(untagged(rows[i]) and POOL_NAME.fullmatch(
                    rows[i]["Received Currency"] or rows[i]["Sent Currency"]) and not NFT.fullmatch(
                    rows[i]["Received Currency"] or rows[i]["Sent Currency"]) for i in ix):
                self.refuse("merge", tx_hash, ix, ["a pool share of a kind this rule does not cover"])
        # With every planned merge done, each position's gain moves by the sum of its items.
        moves = {}
        for item in found:
            e = item["expect"]
            moves[e["position"]] = moves.get(e["position"], ZERO) + Decimal(e["gain_change_usd"])
        for item in found:
            e = item["expect"]
            if sum(o["expect"]["position"] == e["position"] for o in found) > 1:
                e["position_gain_after_all_usd"] = usd(
                    Decimal(e["position_gain_today_usd"]) + moves[e["position"]])
                item["assumptions"].append(
                    "Another merge in this plan is on the same position. With all of them done "
                    "its gain should be $%s." % e["position_gain_after_all_usd"])
        self.items += self.ordered(found)

    def deposit(self, tx_hash, ix, seen):
        token, money, leave, reasons, total = self.fit(ix, "in")
        share = self.sold_share(token[0]) if len(token) == 1 else ZERO
        if len(token) == 1:
            t = self.tx.rows[token[0]]
            if self.lots[(t["Received Currency"], self.gains.minute(self.tx.when[token[0]]))] > 1:
                reasons.append("two deposits to this position in the same minute: the gains "
                               "report cannot tell their lots apart")
        if reasons:
            known = len(token) == 1 and money and all(value(self.tx.rows[i]) > 0 for i in money)
            self.refuse("merge", tx_hash, ix, reasons, -total * share if known else None)
            return []
        name = t["Received Currency"]
        today = self.gains.position_gain(name)
        change = -total * share
        parts = " + ".join("$%s" % usd(value(self.tx.rows[i])) for i in money)
        assumptions = [
            "Expected cost: the value Koinly shows today for what went in (%s). %s"
            % (parts, alike(seen["in"], "deposits")),
            "Expected gain: today's gain less that cost, for the %s of this deposit that is sold. "
            "The value of the sales and the gain on the assets that went in stay as they are."
            % ("whole" if share == 1 else "%.2f%%" % (share * 100)),
        ]
        if len(money) == 1:
            assumptions.append(
                "One asset only, so Koinly may show a plain exchange with no liquidity tag. "
                "That is fine. This export has %s of a one-asset deposit that Koinly grouped "
                "itself." % (seen["in_one"] or "no example"))
        if not any(self.tx.rows[i]["Tag"] == "Cost" for i in ix):
            assumptions.append("There is no separate fee row here: an ETH row may include the "
                               "network fee, about a cent.")
        return [self.merge_item(tx_hash, ix, "in", token + money, leave, assumptions, {
            "position": name,
            "position_cost_usd": usd(total),
            "sold_share": str(share.quantize(Decimal("0.000001"))),
            "position_gain_today_usd": usd(today),
            "position_gain_after_usd": usd(today + change),
            "gain_change_usd": usd(change),
        })]

    def exit(self, tx_hash, ix, seen):
        token, money, leave, reasons, total = self.fit(ix, "out")
        cost = num(self.tx.rows[token[0]]["Sent Cost Basis"]) if len(token) == 1 else None
        name = self.tx.rows[token[0]]["Sent Currency"] if token else ""
        if len(token) == 1:
            minute = self.gains.minute(self.tx.when[token[0]])
            if cost is None or self.gains.missing[(name, minute)]:
                reasons.append("the position token given up has no cost in Koinly. Its deposit has "
                               "to be put right first, or this merge books the whole amount as gain")
        if reasons:
            self.refuse("merge", tx_hash, ix, reasons, total if len(token) == 1 and money else None)
            return []
        today = self.gains.position_gain(name)
        return [self.merge_item(tx_hash, ix, "out", token + money, leave, [
            "Expected proceeds: the value Koinly shows today for what came back ($%s). %s"
            % (usd(total), alike(seen["out"], "exits")),
            "Expected gain: today Koinly sells the position token for $0. With the merge it is "
            "sold for that value. Its cost ($%s) stays as it is." % usd(cost),
            "The Reward and Fee refund rows stay apart, so account rent that came back is not "
            "part of the sale.",
        ], {
            "position": name,
            "proceeds_usd": usd(total),
            "position_gain_today_usd": usd(today),
            "position_gain_after_usd": usd(today + total),
            "gain_change_usd": usd(total),
        })]

    def merge_item(self, tx_hash, ix, side, select, leave, assumptions, expect):
        self.claimed.update(select)
        merged = tx_key(tx_hash) in self.settings.already_merged
        pool = SOLANA_TOKEN.fullmatch(expect["position"])
        label = ("Solana %s-%s" % pool.groups() if pool else
                 "Uniswap v4 position %s" % V4_TOKEN.fullmatch(expect["position"]).group(1))
        return {
            "id": "merge:" + tx_hash,
            "group": "merge",
            "shape": "%s_%d" % ("deposit" if side == "in" else "exit", len(select) - 1),
            "state": "merged_by_you_awaiting_check" if merged else "to_do",
            "title": "%s: %s" % (label, "deposit" if side == "in" else "exit"),
            **self.entry(tx_hash, ix),
            "action": {"kind": "merge", "select": [self.ref(i) for i in select]},
            "leave_alone": leave,
            "expect": expect,
            "assumptions": assumptions,
            "notes": [],
        }

    @staticmethod
    def ordered(found):
        """The merged ones, then the smallest of each shape not yet tried, then by date."""
        found = sorted(found, key=lambda x: x["date_utc"])
        first = [x for x in found if x["state"] != "to_do"]
        tried = {x["shape"] for x in first}
        for x in sorted(found, key=lambda x: abs(Decimal(x["expect"]["gain_change_usd"]))):
            if x["state"] == "to_do" and x["shape"] not in tried:
                tried.add(x["shape"])
                x["notes"].append("No merge of this kind has been tried yet. Do this one alone, "
                                  "and check it before any other like it.")
                first.append(x)
        return first + [x for x in found if x not in first]

    # ---- tags

    def tags(self):
        rewards, claims = [], []
        for tx_hash, ix in self.tx.by_hash.items():
            rows = self.tx.rows
            open_in = [i for i in ix if untagged(rows[i]) and rows[i]["Received Currency"]
                       and i not in self.claimed]
            prize = [i for i in open_in if rows[i]["Received Currency"] in self.settings.reward_assets]
            if prize:
                rewards += self.reward(tx_hash, ix, prize)
            fees = [i for i in open_in if i not in prize]
            if tx_key(tx_hash) in self.settings.fee_transactions:
                claims += self.fee_claim(tx_hash, ix, fees, True)
            else:
                fees = [i for i in fees if rows[i]["TxSrc"].lower() in self.settings.fee_senders]
                if fees:
                    claims += self.fee_claim(tx_hash, ix, fees, False)
        self.items += rewards + claims

    def tag_item(self, group, title, tx_hash, ix, rows, enter, assumptions):
        self.claimed.update(rows)
        income = sum((enter.get(i) or value(self.tx.rows[i]) for i in rows), ZERO)
        change = -sum(((enter.get(i) or ZERO) * self.sold_share(i) for i in rows), ZERO)
        return [{
            "id": "%s:%s" % (group, tx_hash), "group": group, "state": "to_do", "title": title,
            **self.entry(tx_hash, ix),
            "action": {"kind": "tag", "tag": "Reward", "select": [
                self.ref(i, enter_value_usd=usd(enter[i]) if enter.get(i) else None) for i in rows]},
            "leave_alone": [self.ref(i, reason=LEAVE_TAGS.get(
                self.tx.rows[i]["Tag"], "not part of this item")) for i in ix if i not in rows],
            "expect": {"income_added_usd": usd(income), "gain_change_usd": usd(change)},
            "assumptions": assumptions, "notes": [],
        }]

    def reward(self, tx_hash, ix, prize):
        rows = self.tx.rows
        reasons = []
        if len(prize) != 1:
            reasons.append("more than one reward row in one transaction")
        i = prize[0]
        asset = rows[i]["Received Currency"]
        if rows[i]["TxSrc"].lower() != ZERO_ADDRESS:
            reasons.append("the %s came from an address and was not newly issued, as a gauge "
                           "reward is: it may be a transfer" % asset)
        if not any(rows[j]["Sent Currency"] for j in ix):
            reasons.append("nothing shows that your wallet sent this transaction (no fee row)")
        blank = num(rows[i]["Received Cost Basis"]) is None
        amount = self.settings.reward_values.get((tx_key(tx_hash), asset)) if blank else None
        if blank and amount is None:
            reasons.append("Koinly has no value for it, and none was given to this tool")
        if reasons:
            self.refuse("reward", tx_hash, ix, reasons)
            return []
        assumptions = ["The plan counts rewards as income at their value when claimed, unless the "
                       "CPA says otherwise."]
        enter = {}
        if blank and amount >= HALF_CENT:
            enter[i] = amount
            assumptions.append("Koinly has no value here. The one to enter comes from the values "
                               "file. Later sales of this %s then gain that much less." % asset)
        elif blank:
            assumptions.append("It is worth less than half a cent, so there is no value to enter.")
        else:
            assumptions.append("The value is Koinly's own. Tagging does not change any sale.")
        return self.tag_item("reward", "%s reward" % asset, tx_hash, ix, prize, enter, assumptions)

    def fee_claim(self, tx_hash, ix, fees, named):
        rows = self.tx.rows
        reasons = []
        if not fees:
            reasons.append("the settings name this transaction, and it has no untagged row coming in")
        if any(num(rows[i]["Received Cost Basis"]) is None for i in fees):
            reasons.append("Koinly has no value for one of the rows")
        if any(POOL_NAME.fullmatch(rows[i][c]) or NFT.fullmatch(rows[i][c])
               for i in ix for c in ("Sent Currency", "Received Currency")):
            reasons.append("a position moves in the same transaction, so this may be the money "
                           "that was in the pool and not only fees")
        if len({rows[i]["TxSrc"].lower() for i in fees}) > 1:
            reasons.append("the rows come from more than one address")
        if reasons:
            self.refuse("fee_claim", tx_hash, ix, reasons)
            return []
        return self.tag_item("fee_claim", "Pool fees claimed", tx_hash, ix, fees, {}, [
            "The settings name %s as paying pool fees only."
            % ("this transaction" if named else "the sender"),
            "The plan counts them as income at the value Koinly already shows, unless the CPA says "
            "otherwise. Tagging does not change any sale."])

    # ---- fake tokens

    def fakes(self):
        rows, when = self.tx.rows, self.tx.when
        used = {a.lower() for r in rows
                if num(r["Sent Cost Basis"]) is not None or num(r["Received Cost Basis"]) is not None
                for a in (r["TxSrc"], r["TxDest"]) if a} | self.settings.known_addresses
        for tx_hash, ix in self.tx.by_hash.items():
            i = ix[0]
            r = rows[i]
            asset = r["Sent Currency"]
            if (len(ix) != 1 or r["Type"] != "crypto_withdrawal" or not untagged(r)
                    or num(r["Sent Cost Basis"]) is not None):
                continue
            reasons = []
            if not self.gains.missing[(asset, self.gains.minute(when[i]))]:
                reasons.append("the gains report has no 'Missing cost basis' line for it")
            to = r["TxDest"].lower()
            if to in used:
                reasons.append("it goes to an address that real transactions use")
            twin = sorted(a for a in used if a != to and a.startswith("0x")
                          and a[2:5] == to[2:5] and a[-4:] == to[-4:])
            if not twin:
                reasons.append("the address it goes to does not imitate one you use")
            copied = [j for j, o in enumerate(rows)
                      if timedelta(0) < when[i] - when[j] <= COPY_WINDOW
                      and num(o["Sent Cost Basis"]) is not None and o["Sent Currency"] == asset
                      and same_amount(asset, num(r["Sent Amount"]), num(o["Sent Amount"]))]
            if not copied:
                reasons.append("it does not copy an amount you sent in the two days before")
            if reasons:
                self.refuse("fake", tx_hash, ix, reasons)
                continue
            self.claimed.add(i)
            o = rows[max(copied, key=lambda j: when[j])]
            self.items.append({
                "id": "fake:" + tx_hash, "group": "fake", "state": "to_do",
                "title": "Fake %s transfer" % asset, **self.entry(tx_hash, ix),
                "action": {"kind": "mark_spam", "select": [self.ref(i)]},
                "leave_alone": [],
                "expect": {"gain_change_usd": "0.00", "row_disappears": True},
                "assumptions": [
                    "A copy of your own transfer of %s %s on %s, sent to an address that looks like "
                    "%s...%s but is not it. Your wallet paid no fee, so it did not send this."
                    % (o["Sent Amount"], asset, o["Date"], twin[0][:6], twin[0][-4:]),
                    "Expected result: the row goes away or is tagged as spam, and no gain changes.",
                ],
                "notes": ["Koinly shows it as real %s. Mark only this one transaction. If Koinly "
                          "offers to mark the whole currency, stop: that would hide your real %s."
                          % (asset, asset)],
            })

    # ---- what is left

    def leftovers(self):
        named = {tx_key(p["tx_hash"]) for p in self.person}
        alone, pools = [], len(self.person)
        for tx_hash, ix in self.tx.by_hash.items():
            left = [i for i in ix if untagged(self.tx.rows[i]) and i not in self.claimed]
            names = [self.tx.rows[i]["Sent Currency"] or self.tx.rows[i]["Received Currency"]
                     for i in left]
            if tx_hash in named or all(NFT.fullmatch(n) for n in names):
                continue
            rows = [self.tx.rows[i] for i in left]
            merged = any(x["group"] == "merge" and tx_key(x["tx_hash"]) == tx_hash for x in self.items)
            if merged:
                continue
            out = [r for r in rows if r["Sent Currency"]]
            back = [r for r in rows if r["Received Currency"]]
            if any(NFT.fullmatch(n) for n in names):
                self.refuse("pool", tx_hash, ix, [
                    "the position is only an NFT here. There is no position token to merge with"])
            elif len(rows) == 1:
                alone.append((tx_hash, ix, rows[0]))
            else:
                self.refuse("pool", tx_hash, ix, [
                    "%d untagged rows out and %d in, and no position token to merge with. %s"
                    % (len(out), len(back),
                       "It may be money going into a pool, or a swap in pieces" if out else
                       "It may be money coming back from a pool")])
        # A pool exit can pay back one asset only. Its transaction also holds a reward, or its payer
        # pays in the transactions above. A row going out does not count: a gas payment looks the same.
        payers = {ref["koinly"].get("TxSrc", "").lower() for p in self.person[pools:] for ref in p["rows"]
                  if ref["koinly"].get("Received Currency") and not ref["koinly"].get("Tag")}
        payers -= {"", ZERO_ADDRESS}
        rewarded = {tx_key(x["tx_hash"]) for x in self.items if x["group"] == "reward"}
        single, worth = Counter(), {}
        for tx_hash, ix, r in alone:
            way = "out" if r["Sent Currency"] else "in"
            why = way == "in" and (
                "beside a reward this plan tags" if tx_hash in rewarded else
                "from the same address as money in other transactions listed here"
                if r["TxSrc"].lower() in payers else None)
            if why:
                self.refuse("pool", tx_hash, ix, [
                    "one untagged row in, %s, and no position token to merge with. It may be money "
                    "coming back from a pool, and not an ordinary transfer" % why])
            else:
                single[way] += 1
                worth[way] = worth.get(way, ZERO) + value(r)
        self.person[pools:] = sorted(self.person[pools:], key=lambda p: p["date_utc"])
        return {"single_untagged_rows": {
            way: {"count": single[way], "value_usd": usd(worth.get(way, ZERO))} for way in ("in", "out")}}


def alike(counts, what):
    if not counts[1]:
        return "This export has none of Koinly's own grouped %s to compare with." % what
    return "Koinly books its own grouped %s this way: %d of %d in this export." % (what, *counts)


def same_amount(asset, fake, real):
    """Equal, or for ETH just under: Koinly adds the network fee to some ETH rows."""
    if fake == real:
        return True
    return asset == "ETH" and ZERO < real - fake <= real * Decimal("0.005")


APPLY = [
    "Apply only the items ticked in the approval file, and only when its plan_id is this plan's.",
    "Skip every item whose state is not to_do.",
    "Apply one item at a time, in the order of this list.",
    "Before each one, find its rows by hash and compare every column under 'select' with the page.",
    "Touch no row under 'leave_alone'.",
    "After each one, compare with 'expect'. At the first result that differs, stop and ask.",
]


def build(transactions, gains, settings):
    p = Planner(transactions, gains, settings)
    p.fakes()
    fakes, p.items = p.items, []
    p.merges()
    p.tags()
    p.items += fakes
    not_covered = p.leftovers()
    # In a later export a merged position has its cost, so it is no longer an item. A mistyped
    # hash looks the same from here, so they are named and not passed over.
    settled = sorted(settings.already_merged
                     - {tx_key(x["tx_hash"]) for x in p.items if x["group"] == "merge"})
    unknown = p.settings.fee_transactions - set(p.tx.by_hash)
    if unknown:
        raise ExportError("the settings name fee claims that are not in the export: "
                          + ", ".join(sorted(unknown)))
    for n, item in enumerate(p.items, 1):
        item["order"] = n
    totals = {"capital_gain_today_usd": usd(gains.total), "groups": {}}
    after = gains.total
    for group in ("merge", "reward", "fee_claim", "fake"):
        mine = [x for x in p.items if x["group"] == group]
        change = sum((Decimal(x["expect"]["gain_change_usd"]) for x in mine), ZERO)
        after += change
        totals["groups"][group] = {
            "count": len(mine), "gain_change_usd": usd(change),
            "income_added_usd": usd(sum((Decimal(x["expect"].get("income_added_usd", 0))
                                         for x in mine), ZERO)),
        }
    totals["capital_gain_after_usd"] = usd(after)
    totals["income_added_usd"] = usd(sum((Decimal(g["income_added_usd"])
                                          for g in totals["groups"].values()), ZERO))
    totals["needs_a_person"] = dict(sorted(Counter(x["kind"] for x in p.person).items()))
    held = [Decimal(x["gain_effect_if_merged_usd"]) for x in p.person if x["gain_effect_if_merged_usd"]]
    totals["needs_a_person_gain_effect_usd"] = usd(sum(held, ZERO))
    plan = {
        "format": FORMAT,
        "notice": NOTICE,
        "source": {
            "transactions": {"file": transactions.name, "sha256": transactions.sha256,
                             "rows": len(transactions.rows),
                             "last_row_utc": transactions.last.strftime("%Y-%m-%d %H:%M:%S UTC")},
            "gains": {"file": gains.name, "sha256": gains.sha256, "rows": len(gains.rows)},
        },
        "time_zone": settings.time_zone,
        "how_to_apply": APPLY,
        "totals": totals,
        "items": p.items,
        "needs_a_person": p.person,
        "not_covered": not_covered,
        "already_merged_not_in_this_plan": settled,
        # The first export as it was, so that `check` can name every row that changed since.
        "baseline": {"columns": TX_COLUMNS,
                     "rows": [[r[c] for c in TX_COLUMNS] for r in transactions.rows]},
    }
    # The ticks belong to these exact items and numbers: any change gives another id.
    digest = hashlib.sha256(json.dumps(
        [plan["items"], plan["needs_a_person"], transactions.sha256, gains.sha256],
        sort_keys=True).encode()).hexdigest()
    return {"format": plan.pop("format"), "plan_id": digest[:16], **plan}
