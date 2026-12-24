"""Compares a newer export with the plan: each item, and then every other row that changed."""

from __future__ import annotations

from collections import Counter
from decimal import Decimal

from .export import CENT, COMPUTED, FIXED, TX_COLUMNS, ZERO, ExportError, Transactions, num, tx_key, usd
from .plan import FORMAT as PLAN_FORMAT
from .plan import untagged, value

FORMAT = "nocknock-koinly-check/1"
DONE, NOT_DONE, DIFFERENT = "done_as_expected", "not_done", "done_but_different"
# The settings say a person already made this merge, and the newer export does not show it.
NOT_SHOWN = "said_merged_not_shown"
SPAM_TAGS = {"spam", "ignored", "ignore", "scam"}
HOW_TOLD_APART = (
    "A change counts as Koinly's recalculation only when all of this is true: only the cost or the "
    "gain of a sale moved; the gain fell by what the cost rose; the asset is one that a done "
    "item touches; the sale is not older than that item; and, asset by asset, the moved costs add "
    "up to what the done items brought in. Everything else is listed as not explained. A wrong "
    "click normally changes something else as well (a tag, a type, a value, an amount, or a row "
    "that comes or goes), and that puts it on that list."
)


def money(row, column):
    return num(row[column]) or ZERO


def total(rows, column):
    return sum((money(r, column) for r in rows), ZERO)


def shown(row):
    return {c: row[c] for c in TX_COLUMNS if row[c]}


def changed(old, new):
    """The columns that differ. 0.0 and 0.00 are the same number; a blank and a zero are not."""
    return [c for c in TX_COLUMNS if old[c] != new[c]
            and not (c in COMPUTED and num(old[c]) == num(new[c]))]


def same(a, b, columns):
    return all(a[c] == b[c] for c in columns)


class Checker:
    def __init__(self, plan, newer):
        if plan.get("format") != PLAN_FORMAT:
            raise ExportError("this is not a plan made by this tool")
        if plan["baseline"]["columns"] != TX_COLUMNS:
            raise ExportError("the plan was made by another version of this tool")
        self.plan = plan
        self.old = Transactions([dict(zip(TX_COLUMNS, r)) for r in plan["baseline"]["rows"]],
                                "the plan")
        self.new = newer
        if newer.last < self.old.last:
            raise ExportError("this export ends before the one the plan was made from: "
                              "download a newer one")
        known = set(newer.by_hash)
        if sum(h in known for h in self.old.by_hash) * 2 < len(self.old.by_hash):
            raise ExportError("fewer than half of the plan's transactions are in this export: "
                              "another account or another year")
        self.used_old, self.used_new = set(), set()
        # {asset: [from when a sale may move, cost the done items brought to sales]}
        self.reach = {}

    # ---- one item

    def rows_now(self, item):
        """The transaction's rows in the newer export: by hash, and if Koinly dropped the hash,
        by the exact time, asset and amount of the rows to select."""
        ix = list(self.new.by_hash.get(tx_key(item["tx_hash"]), []))
        for ref in item["action"]["select"]:
            old = ref["koinly"]
            for side in ("Sent", "Received"):
                asset, amount = old.get(side + " Currency"), old.get(side + " Amount")
                if not asset or any(self.new.rows[i][side + " Currency"] == asset for i in ix):
                    continue
                ix += [i for i, r in enumerate(self.new.rows)
                       if i not in ix and not r["TxHash"] and r["Date"] == old["Date"]
                       and r[side + " Currency"] == asset
                       and num(r[side + " Amount"]) == num(amount)]
        return sorted(ix)

    def touch(self, asset, when, cost=ZERO):
        since, sofar = self.reach.get(asset, (when, ZERO))
        self.reach[asset] = (min(since, when), sofar + cost)

    def untouched(self, item):
        """The rows to select are all still there as they were, Koinly's own numbers aside."""
        now = [self.new.rows[i] for i in self.rows_now(item)]
        left = list(now)
        for ref in item["action"]["select"]:
            old = self.old.rows[ref["row"]]
            hit = next((r for r in left if same(r, old, FIXED)), None)
            if hit is None:
                return False
            left.remove(hit)
        return True

    def left_alone(self, item, now, differs):
        others = {ref["row"] for x in self.plan["items"] if x is not item
                  for ref in x["action"]["select"]}
        pool = list(now)
        for ref in item["leave_alone"]:
            if ref["row"] in others:
                continue
            old = self.old.rows[ref["row"]]
            hit = next((r for r in pool if same(r, old, FIXED)), None)
            if hit is None:
                name = old["Sent Currency"] or old["Received Currency"]
                differs.append(finding("a row to leave alone (%s%s)" % (
                    name, ", " + old["Tag"] if old["Tag"] else ""), "still there", "gone or changed"))
            else:
                pool.remove(hit)

    def stray(self, item, old, rows, differs):
        """What a merge does not change: any tag but its own, any new party, time, note or fee.

        These rows are not on the list of other rows that changed, so it has to be said here."""
        tag = "Liquidity in" if item["shape"].startswith("deposit") else "Liquidity out"
        # Koinly gives merged rows the addresses of the transaction itself. Its other rows had
        # them before, the network fee's for one; an address none of them had is still reported.
        whole = [self.old.rows[i] for i in self.old.by_hash.get(tx_key(item["tx_hash"]), [])]
        for r in rows:
            name = r["Sent Currency"] or r["Received Currency"]
            for c in FIXED:
                if c in ("Sent Amount", "Received Amount", "Fee Amount"):
                    continue
                # A merged row can take each cell from any of its rows, and can leave one blank.
                may = {"Tag": {tag}, "Type": {o["Type"] for o in old} | {"exchange"}}.get(
                    c, {o[c] for o in (whole if c in ("TxSrc", "TxDest") else old)} - {""})
                if r[c] and r[c] not in may:
                    differs.append(finding("%s of the %s row" % (c, name),
                                           " or ".join(["blank", *sorted(may)]), r[c]))
        for c in ("Fee Amount", "Fee Value (USD)"):
            if total(rows, c) != total(old, c):
                differs.append(finding(c, str(total(old, c)), str(total(rows, c))))

    def merge(self, item):
        refs = [ref["row"] for ref in item["action"]["select"]]
        old = [self.old.rows[i] for i in refs]
        expect = item["expect"]
        token = expect["position"]
        side = "Received" if item["shape"].startswith("deposit") else "Sent"
        other = "Sent" if side == "Received" else "Received"
        ix = self.rows_now(item)
        now = [self.new.rows[i] for i in ix]
        cost_column = "Received Cost Basis" if side == "Received" else "Sent Cost Basis"
        tokens = [r for r in now if r[side + " Currency"] == token]
        numbers = {}
        typed = ZERO
        if self.untouched(item):
            typed = total(tokens, cost_column) if side == "Received" else ZERO
            if not typed:
                return NOT_DONE, [], numbers
            # The numbers may be right, but nothing was merged. Say so, and let a person decide.
            differs = [finding("the rows", "merged", "still separate, with a cost typed in")]
        else:
            differs = []

        amount = sum((num(r[side + " Amount"]) for r in old if r[side + " Currency"] == token), ZERO)
        got = sum((num(r[side + " Amount"]) for r in tokens), ZERO)
        if got != amount:
            differs.append(finding("amount of the position token", str(amount), str(got)))
        assets = [(r[other + " Currency"], num(r[other + " Amount"])) for r in old
                  if r[other + " Currency"]]
        legs = []
        for asset, sent in assets:
            mine = [r for r in now if r[other + " Currency"] == asset and r["Tag"] not in
                    ("Cost", "Reward", "Other fee", "Fee refund")
                    and (not untagged(r) or num(r[other + " Amount"]) == sent)]
            legs += mine
            got = sum((num(r[other + " Amount"]) for r in mine), ZERO)
            if got != sent:
                differs.append(finding("amount of %s" % asset, str(sent), str(got)))
            if not typed and any(untagged(r) for r in mine):
                differs.append(finding("the %s row" % asset, "part of the merge", "still separate"))
        room = CENT * (len(old) + 1)
        if side == "Received":
            wanted, found = Decimal(expect["position_cost_usd"]), total(tokens, cost_column)
            self.compare(differs, numbers, "cost of the position", wanted, found, room)
            was = total([r for r in old if r["Sent Currency"]], "Gain (USD)")
            is_now = sum((money(r, "Gain (USD)") for r in unique(legs)), ZERO)
            self.compare(differs, numbers, "gain on what went in", was, is_now, room)
            self.compare(differs, numbers, "cost of what went in", total(old, "Sent Cost Basis"),
                         total(unique(legs), "Sent Cost Basis"), room)
            self.compare(differs, numbers, "value of what went in", wanted,
                         total(unique(legs), "Net Value (USD)"), room)
            # Koinly's own grouped deposits show the value on the token's row too; before, it is zero.
            if total(tokens, "Net Value (USD)"):
                self.compare(differs, numbers, "value on the position", wanted,
                             total(tokens, "Net Value (USD)"), room)
        else:
            wanted = Decimal(expect["proceeds_usd"])
            found = total(unique(legs), "Received Cost Basis")
            self.compare(differs, numbers, "value of what came back", wanted, found, room)
            # A deposit to the same position that is put right as well moves this cost.
            if not any(x is not item and x["expect"].get("position") == token for x in self.plan["items"]):
                self.compare(differs, numbers, "cost of the position", total(old, "Sent Cost Basis"),
                             total(tokens, "Sent Cost Basis"), room)
        self.stray(item, old, unique(tokens + legs), differs)
        self.left_alone(item, now, differs)

        when = min(self.old.when[i] for i in refs)
        moved = found * Decimal(expect["sold_share"]) if side == "Received" else ZERO
        self.touch(token, when, moved)
        for asset, _ in assets:
            self.touch(asset, when)
        self.used_old.update(refs)
        self.used_new.update(i for i in ix if any(self.new.rows[i] is r for r in tokens + legs))
        return DIFFERENT if differs else DONE, differs, numbers

    @staticmethod
    def compare(differs, numbers, what, wanted, found, room):
        numbers[what] = {"expected_usd": usd(wanted), "found_usd": usd(found)}
        if abs(wanted - found) > room:
            differs.append(finding(what, "$" + usd(wanted), "$" + usd(found)))

    def tag(self, item):
        differs, numbers, done = [], {}, False
        now = self.rows_now(item)
        room = Decimal("0.011")
        for ref in item["action"]["select"]:
            old = self.old.rows[ref["row"]]
            asset, amount = old["Received Currency"], num(old["Received Amount"])
            hits = [i for i in now if i not in self.used_new
                    and self.new.rows[i]["Received Currency"] == asset
                    and num(self.new.rows[i]["Received Amount"]) == amount]
            if not hits:
                done = True
                differs.append(finding("the %s row" % asset, "tagged Reward", "gone or changed"))
                self.used_old.add(ref["row"])
                continue
            i = hits[0]
            r = self.new.rows[i]
            if same(r, old, TX_COLUMNS):
                differs.append(finding("the %s row" % asset, "tagged Reward", "as before"))
                continue
            done = True
            self.used_old.add(ref["row"])
            self.used_new.add(i)
            if r["Tag"] != "Reward":
                differs.append(finding("tag of the %s row" % asset, "Reward", r["Tag"] or "none"))
            moved = [c for c in changed(old, r)
                     if c not in ("Tag", "Received Cost Basis", "Net Value (USD)")]
            if moved:
                differs.append(finding("the %s row" % asset, "only its tag changes",
                                       "also changed: " + ", ".join(moved)))
            wanted = Decimal(ref.get("enter_value_usd") or value(old))
            found = num(r["Received Cost Basis"]) or ZERO
            self.compare(differs, numbers, "value of the %s" % asset, wanted, found, room)
            self.compare(differs, numbers, "net value of the %s" % asset, wanted, value(r), room)
            share = Decimal(item["expect"]["gain_change_usd"])
            entered = Decimal(ref.get("enter_value_usd") or 0)
            added = found - money(old, "Received Cost Basis")
            self.touch(asset, self.old.when[ref["row"]],
                       added * (-share / entered if entered else 0))
        if not done:
            return NOT_DONE, [], numbers
        self.left_alone(item, [self.new.rows[i] for i in now], differs)
        return DIFFERENT if differs else DONE, differs, numbers

    def spam(self, item):
        ref = item["action"]["select"][0]
        old = self.old.rows[ref["row"]]
        now = self.rows_now(item)
        if self.untouched(item):
            return NOT_DONE, [], {}
        self.used_old.add(ref["row"])
        self.used_new.update(now)
        self.touch(old["Sent Currency"], self.old.when[ref["row"]])
        rows = [self.new.rows[i] for i in now]
        if all(r["Tag"].lower() in SPAM_TAGS for r in rows):
            return DONE, [], {}
        return DIFFERENT, [finding("the row", "gone, or tagged as spam", "there, as %s%s" % (
            rows[0]["Type"], ", " + rows[0]["Tag"] if rows[0]["Tag"] else ""))], {}

    def positions(self, results):
        """The gain on each merged position: what was there, less what the done items explain."""
        by_position = {}
        for item, res in results:
            if item["group"] == "merge" and res["result"] != NOT_DONE:
                by_position.setdefault(item["expect"]["position"], []).append((item, res))
        for token, group in by_position.items():
            before = [r for r in self.old.rows if r["Sent Currency"] == token]
            after = [r for r, w in zip(self.new.rows, self.new.when)
                     if r["Sent Currency"] == token and w <= self.old.last]
            change = sum((Decimal(i["expect"]["gain_change_usd"]) for i, _ in group), ZERO)
            wanted = total(before, "Gain (USD)") + change
            found = total(after, "Gain (USD)")
            room = CENT * (len(before) + len(group) + 2)
            for item, res in group:
                self.compare(res["differs"], res["numbers"], "gain on the position", wanted, found, room)
                if res["differs"]:
                    res["result"] = DIFFERENT

    # ---- every other row

    def others(self):
        """Pairs up what is left, from the strictest match to the loosest."""
        left_old = [i for i in range(len(self.old.rows)) if i not in self.used_old]
        left_new = [i for i in range(len(self.new.rows)) if i not in self.used_new]
        loose = ["Date", "TxHash", "Sent Amount", "Sent Currency", "Received Amount", "Received Currency"]
        pairs = []
        for columns in (TX_COLUMNS, FIXED, loose, ["TxHash", "Sent Currency", "Received Currency"],
                        ["Date", "Sent Currency", "Received Currency"]):
            shelf = {}
            for i in left_new:
                shelf.setdefault(tuple(self.new.rows[i][c] for c in columns), []).append(i)
            unmatched = []
            for i in left_old:
                key = tuple(self.old.rows[i][c] for c in columns)
                # A row with no hash is only paired on everything, or on all that is fixed.
                if shelf.get(key) and (columns in (TX_COLUMNS, FIXED) or self.old.rows[i]["TxHash"]):
                    j = shelf[key].pop(0)
                    left_new.remove(j)
                    if changed(self.old.rows[i], self.new.rows[j]):
                        pairs.append((i, j))
                else:
                    unmatched.append(i)
            left_old = unmatched

        knock, odd = [], []
        for i, j in pairs:
            why = self.not_a_recalculation(i, j)
            (odd if why else knock).append({
                "tx_hash": self.old.rows[i]["TxHash"], "date_utc": self.old.rows[i]["Date"],
                "asset": self.old.rows[i]["Sent Currency"] or self.old.rows[i]["Received Currency"],
                "why": why, "changed": [
                    {"column": c, "before": self.old.rows[i][c], "after": self.new.rows[j][c]}
                    for c in changed(self.old.rows[i], self.new.rows[j])],
                "before": shown(self.old.rows[i]), "after": shown(self.new.rows[j])})
        for i in left_old:
            r = self.old.rows[i]
            odd.append({"tx_hash": r["TxHash"], "date_utc": r["Date"],
                        "asset": r["Sent Currency"] or r["Received Currency"],
                        "why": "this row is gone", "changed": [], "before": shown(r), "after": None})
        fresh = []
        for j in left_new:
            r = self.new.rows[j]
            row = {"tx_hash": r["TxHash"], "date_utc": r["Date"],
                   "asset": r["Sent Currency"] or r["Received Currency"],
                   "changed": [], "before": None, "after": shown(r)}
            if self.new.when[j] > self.old.last:
                fresh.append({**row, "why": "newer than the first export"})
            else:
                odd.append({**row, "why": "this row is new, and dated inside the first export's time"})
        odd.sort(key=lambda r: (r["date_utc"], r["tx_hash"]))
        return knock, odd, fresh

    def not_a_recalculation(self, i, j):
        """Why this change is more than Koinly working out later sales again, or None."""
        old, new = self.old.rows[i], self.new.rows[j]
        moved = changed(old, new)
        fixed = [c for c in moved if c not in COMPUTED]
        if fixed:
            return "changed by hand or by a new sync: " + ", ".join(fixed)
        may = {"Sent Cost Basis", "Gain (USD)"}
        if old["Type"] == "transfer":
            may.add("Received Cost Basis")
        if set(moved) - may:
            return "its value changed: " + ", ".join(c for c in moved if c not in may)
        asset = old["Sent Currency"]
        if asset not in self.reach:
            return "no done item touches %s" % (asset or old["Received Currency"])
        if self.old.when[i] < self.reach[asset][0]:
            return "it is older than the first done item that touches %s" % asset
        if old["Type"] != "transfer":
            # The two moves, not the gain itself: Koinly can add a swap's network fee to its gain.
            off = sum((money(new, c) - money(old, c) for c in ("Sent Cost Basis", "Gain (USD)")), ZERO)
            if abs(off) > Decimal("0.021"):
                return "its gain did not move by what its cost moved"
        return None

    def by_asset(self, knock, results):
        """Asset by asset: do the moved costs add up to what the done items explain?"""
        moved, count = Counter(), Counter()
        for k in knock:
            if (k["after"] or {}).get("Type") == "transfer":
                continue
            moved[k["asset"]] += (num(k["after"].get("Sent Cost Basis")) or ZERO) - (
                num(k["before"].get("Sent Cost Basis")) or ZERO)
            count[k["asset"]] += 1
        out = []
        for asset, (_, explained) in sorted(self.reach.items()):
            found = moved.get(asset, ZERO)
            # Each row is rounded to the cent by Koinly, before and after.
            room = CENT * (count[asset] + 3)
            if count[asset] or abs(explained) > room:
                out.append({"asset": asset, "rows": count[asset], "cost_moved_usd": usd(found),
                            "cost_explained_usd": usd(explained),
                            "adds_up": abs(found - explained) <= room})
        return out

    def run(self):
        how = {"merge": self.merge, "reward": self.tag, "fee_claim": self.tag, "fake": self.spam}
        results = []
        for item in self.plan["items"]:
            result, differs, numbers = how[item["group"]](item)
            results.append((item, {"id": item["id"], "group": item["group"], "title": item["title"],
                                   "tx_hash": item["tx_hash"], "date_people": item["date_people"],
                                   "date_utc": item["date_utc"], "state_in_plan": item["state"],
                                   "result": result, "differs": differs, "numbers": numbers}))
        self.positions(results)
        knock, odd, fresh = self.others()
        assets = self.by_asset(knock, results)
        for item, res in results:
            if item["state"] != "to_do" and res["result"] == NOT_DONE:
                res["result"] = NOT_SHOWN
        items = [r for _, r in results]
        counts = {k: sum(r["result"] == k for r in items) for k in (DONE, NOT_DONE, DIFFERENT, NOT_SHOWN)}
        stop = bool(counts[DIFFERENT] or counts[NOT_SHOWN] or odd or any(not a["adds_up"] for a in assets))
        return {
            "format": FORMAT,
            "plan_id": self.plan["plan_id"],
            "notice": "Nothing has been sent to Koinly. This only compares two files on this machine.",
            "source": {"transactions": {
                "file": self.new.name, "sha256": self.new.sha256, "rows": len(self.new.rows),
                "last_row_utc": self.new.last.strftime("%Y-%m-%d %H:%M:%S UTC"),
                "same_file_as_the_plan":
                    self.new.sha256 == self.plan["source"]["transactions"]["sha256"]}},
            "verdict": "stop_and_look" if stop else "as_expected",
            "counts": {**counts, "not_explained": len(odd), "recalculated": len(knock), "new": len(fresh)},
            "items": items,
            "not_explained": odd,
            "recalculated_by_asset": assets,
            "recalculated": knock,
            "how_told_apart": HOW_TOLD_APART,
            "new": fresh,
        }


def unique(rows):
    """One exchange row can be both legs: count its money once."""
    seen, out = set(), []
    for r in rows:
        if id(r) not in seen:
            seen.add(id(r))
            out.append(r)
    return out


def finding(what, expected, found):
    return {"what": what, "expected": expected, "found": found}
