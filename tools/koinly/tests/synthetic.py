"""An invented account. No row, amount, hash or address here comes from a real export."""

import csv
import io
import os
import sys
from decimal import Decimal

sys.path.insert(0, os.path.join(os.path.dirname(os.path.realpath(__file__)), ".."))

from kmerge import check, export, page, plan  # noqa: E402,F401

ME, POOL, ROUTER = "0x" + "11" * 20, "0x" + "ab" * 20, "0x" + "cd" * 20
FAKE_ROUTER = "0xcdc" + "0" * 33 + "cdcd"
FEES = "0x" + "ef" * 20
ZERO_ADDRESS = "0x" + "0" * 40
SOL_POOL = "LP-AAA-BBB-" + "X" * 40 + "-DLMM-CLPOS"
SOL_OTHER = "LP-AAA-SOL-" + "Y" * 40 + "-DLMM-CLPOS"
DAY = "2026-07-%02d 15:00:00 UTC"


def h(n):
    return "0x" + ("%02x" % n) * 32


def sol(n):
    return "SoL" + "AbCdEfGh"[n % 8] * 80 + "%05d" % n


def v4(n):
    return "UNI-V4-POS-%d-LIQUIDITY" % n


def tx(day, kind, tx_hash, sent=None, got=None, tag="", cost="", basis="", gain="", net="0.0",
       src=ME, dst=POOL, wallet="Test wallet", when=None):
    row = dict.fromkeys(export.TX_COLUMNS, "")
    row.update({"Date": when or DAY % day, "Type": kind, "Tag": tag, "TxHash": tx_hash,
                "Sent Cost Basis": cost, "Received Cost Basis": basis, "Gain (USD)": gain,
                "Net Value (USD)": net, "TxSrc": src, "TxDest": dst})
    if sent:
        row.update({"Sending Wallet": wallet, "Sent Amount": sent[0], "Sent Currency": sent[1]})
    if got:
        row.update({"Receiving Wallet": wallet, "Received Amount": got[0], "Received Currency": got[1]})
    return row


def out(day, tx_hash, amount, asset, cost, net, **more):
    gain = str(Decimal(net) - Decimal(cost)) if cost else ""
    return tx(day, "crypto_withdrawal", tx_hash, sent=(amount, asset), cost=cost, net=net, gain=gain, **more)


def got(day, tx_hash, amount, asset, net="", **more):
    more.setdefault("src", POOL)
    more.setdefault("dst", ME)
    return tx(day, "crypto_deposit", tx_hash, got=(amount, asset), basis=net, net=net or "0.0", **more)


def fee(day, tx_hash, **more):
    return out(day, tx_hash, "0.00001", "ETH", "0.01", "0.01", tag="Cost", dst=ROUTER, **more)


def exchange(day, tx_hash, amount, asset, cost, amount_in, asset_in, net):
    gain = str(Decimal(net) - Decimal(cost or 0))
    return tx(day, "exchange", tx_hash, sent=(amount, asset), got=(amount_in, asset_in), cost=cost,
              basis=net, net=net, gain=gain)


class Account:
    """Rows and the matching lines of the gains report."""

    def __init__(self):
        self.rows, self.gains = [], []

    def add(self, *rows):
        self.rows += rows
        return self

    def sold(self, day, bought, asset, amount, cost, proceeds, notes=""):
        # July in New York is four hours behind UTC.
        self.gains.append({
            "Date Sold": "2026-07-%02d 11:00" % day, "Date Acquired": "2026-07-%02d 11:00" % bought,
            "Asset": asset, "Amount": amount, "Cost (USD)": cost, "Proceeds (USD)": proceeds,
            "Gain / loss": str(Decimal(proceeds) - Decimal(cost)), "Notes": notes,
            "Wallet Name": "Test wallet", "Holding period": "Short term"})
        return self

    def transactions(self):
        return export.Transactions([dict(r) for r in self.rows], "synthetic", "0" * 64)

    def plan(self, **settings):
        s = plan.Settings(settings)
        return plan.build(self.transactions(),
                          export.Gains([dict(g) for g in self.gains], export.zone_named(s.time_zone),
                                       "synthetic", "1" * 64), s)


def deposit(day, n, tx_hash, usdc="100.00", nock=("5,000.00", "40.00", "50.00")):
    """A Uniswap v4 deposit as Koinly shows it: the money goes out, the position comes in at no cost."""
    rows = [got(day, tx_hash, "1", "UNI-V4-POSM#%d" % n, src=ZERO_ADDRESS),
            got(day, tx_hash, "2.00", v4(n)), fee(day, tx_hash),
            out(day, tx_hash, usdc, "USDC", usdc, usdc)]
    if nock:
        rows.append(out(day, tx_hash, nock[0], "NOCK", nock[1], nock[2]))
    return rows


def full():
    """One of everything, and an ordinary life around it."""
    a = Account()
    a.add(*deposit(2, 900001, h(1)))
    a.add(*deposit(3, 900002, h(2), usdc="30.00", nock=None))
    a.add(exchange(5, h(3), "2.00", v4(900001), "", "15,000.00", "NOCK", "160.00"))
    a.add(exchange(6, h(4), "2.00", v4(900002), "", "31.00", "USDC", "31.00"))
    a.sold(5, 2, v4(900001), "2.00", "0.0", "160.00").sold(6, 3, v4(900002), "2.00", "0.0", "31.00")
    # A Solana exit whose position token has a cost.
    a.add(got(7, sol(1), "900.00", "AAA", "70.00"), got(7, sol(1), "20.00", "BBB", "20.00"),
          got(7, sol(1), "3.00", "AAA", "0.30", tag="Reward"),
          got(7, sol(1), "0.05", "SOL", "5.00", tag="Fee refund"),
          out(7, sol(1), "0.0001", "SOL", "0.01", "0.01", tag="Cost"),
          out(7, sol(1), "50.00", SOL_POOL, "95.00", "0.0"))
    a.sold(7, 1, SOL_POOL, "50.00", "95.00", "0.0")
    # An AERO reward with no value, one with, and a later sale of both.
    a.add(got(8, h(5), "10.00", "AERO", src=ZERO_ADDRESS), fee(8, h(5)))
    a.add(got(9, h(6), "10.00", "AERO", "4.00", src=ZERO_ADDRESS), fee(9, h(6)))
    a.add(exchange(10, h(7), "20.00", "AERO", "4.00", "9.00", "USDC", "9.00"))
    a.sold(10, 8, "AERO", "10.00", "0.0", "4.50").sold(10, 9, "AERO", "10.00", "4.00", "4.50")
    # Pool fees from the known payer.
    a.add(got(11, h(8), "300.00", "NOCK", "3.00", src=FEES), got(11, h(8), "2.00", "USDC", "2.00", src=FEES),
          fee(11, h(8)))
    # A real payment to the router, and the copy a stranger made of it.
    a.add(out(12, h(9), "77.00", "USDC", "77.00", "77.00", dst=ROUTER), fee(12, h(9)))
    a.add(out(13, h(10), "77.00", "USDC", "", "0.0", dst=FAKE_ROUTER))
    a.sold(13, 13, "USDC", "77.00", "0.0", "0.0", "Missing cost basis")
    a.add(out(14, h(11), "1,000.00", "NOCK", "8.00", "9.00"), fee(14, h(11)))
    a.sold(14, 5, "NOCK", "1,000.00", "8.00", "9.00")
    return a


SETTINGS = {"fee_claim_senders": [FEES], "reward_values": [[h(5), "AERO", "3.50"]]}


def merge(rows, tx_hash, side="in"):
    """What Koinly writes when a person merges.

    A deposit of two assets: as its export showed the first one made by hand (2026-12-23). Its
    three rows get the tag, and the addresses of the transaction itself, which its network fee
    row had before. The other shapes: as it books the ones it grouped itself."""
    rows = [dict(r) for r in rows]
    mine = [r for r in rows if r["TxHash"] == tx_hash and not r["Tag"] and "POSM" not in r["Received Currency"]]
    given = [r for r in mine if r["Sent Currency"]]
    back = [r for r in mine if r["Received Currency"]]
    money = given if side == "in" else back
    worth = str(sum(Decimal(r["Net Value (USD)"]) for r in money))
    if len(given) == len(back) == 1:
        one = dict(given[0])
        for c in ("Receiving Wallet", "Received Amount", "Received Currency"):
            one[c] = back[0][c]
        one.update({"Type": "exchange", "Received Cost Basis": worth, "Net Value (USD)": worth,
                    "Gain (USD)": str(Decimal(worth) - Decimal(one["Sent Cost Basis"] or 0))})
        at = rows.index(given[0])
        rows[at] = one
        rows.remove(back[0])
        return rows
    itself = next((r for r in rows if r["TxHash"] == tx_hash and r["Tag"] == "Cost"), None)
    for r in mine:
        if itself:
            r.update({"TxSrc": itself["TxSrc"], "TxDest": itself["TxDest"]})
        r["Tag"] = "Liquidity in" if side == "in" else "Liquidity out"
        if side == "in" and r in back:
            r.update({"Received Cost Basis": worth, "Net Value (USD)": worth})
        if side == "out" and r in given:
            r.update({"Net Value (USD)": worth, "Gain (USD)": str(Decimal(worth) - Decimal(r["Sent Cost Basis"]))})
    return rows


def recost(rows, asset, tx_hash, cost):
    """A later sale worked out again: its cost, and so its gain, and nothing else."""
    rows = [dict(r) for r in rows]
    for r in rows:
        if r["TxHash"] == tx_hash and r["Sent Currency"] == asset:
            r["Sent Cost Basis"] = cost
            r["Gain (USD)"] = str(Decimal(r["Net Value (USD)"]) - Decimal(cost))
    return rows


def run_check(made, rows):
    return check.Checker(made, export.Transactions([dict(r) for r in rows], "newer", "2" * 64)).run()


def as_csv(rows, columns, title):
    f = io.StringIO()
    f.write(title + "\n\n")
    w = csv.DictWriter(f, columns)
    w.writeheader()
    w.writerows(rows)
    return f.getvalue()
