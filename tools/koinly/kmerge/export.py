"""Reading Koinly's CSV exports. Nothing here writes, and nothing here uses the network."""

from __future__ import annotations

import csv
import hashlib
import io
import re
from collections import Counter
from datetime import datetime, timezone
from decimal import Decimal, InvalidOperation
from zoneinfo import ZoneInfo, ZoneInfoNotFoundError

TX_COLUMNS = [
    "Date", "Type", "Tag",
    "Sending Wallet", "Sent Amount", "Sent Currency", "Sent Cost Basis",
    "Receiving Wallet", "Received Amount", "Received Currency", "Received Cost Basis",
    "Fee Amount", "Fee Currency", "Gain (USD)", "Net Value (USD)", "Fee Value (USD)",
    "TxSrc", "TxDest", "TxHash", "Description",
]
GAIN_COLUMNS = [
    "Date Sold", "Date Acquired", "Asset", "Amount", "Cost (USD)", "Proceeds (USD)",
    "Gain / loss", "Notes",
]
# What Koinly works out by itself. Everything else in a row is what happened, or what a
# person set: a change there is never "just the recalculation".
COMPUTED = {
    "Sent Cost Basis", "Received Cost Basis", "Gain (USD)", "Net Value (USD)", "Fee Value (USD)",
}
FIXED = [c for c in TX_COLUMNS if c not in COMPUTED]

CENT = Decimal("0.01")
ZERO = Decimal(0)


class ExportError(Exception):
    """The file is not the export it should be. Nothing is planned or checked."""


def clean(text):
    """Token names come from strangers: no control or invisible formatting characters."""
    return re.sub(r"[\x00-\x1f\x7f-\x9f\u200b-\u200f\u202a-\u202e\u2060-\u2069\ufeff]", " ", text or "").strip()


def num(text):
    """The number in a cell, or None when the cell is blank. A blank is not a zero."""
    text = (text or "").replace(",", "").replace("$", "").strip()
    if not text:
        return None
    try:
        value = Decimal(text)
    except InvalidOperation:
        raise ExportError("a cell that should be a number is %r" % clean(text)[:40]) from None
    if not value.is_finite():
        raise ExportError("a cell that should be a number is %r" % clean(text)[:40])
    return value


def usd(value):
    """Dollars to the cent, as text. JSON carries text so that no reader rounds again."""
    value = value.quantize(CENT)
    return str(ZERO.quantize(CENT) if value == 0 else value)


def _table(data, columns, name):
    try:
        text = data.decode("utf-8-sig")
    except UnicodeDecodeError:
        raise ExportError("%s is not a UTF-8 text file" % name) from None
    lines = list(csv.reader(io.StringIO(text, newline="")))
    for at, line in enumerate(lines[:10]):
        if set(columns) <= {c.strip() for c in line}:
            break
    else:
        raise ExportError(
            "%s does not have Koinly's columns (%s, ...)" % (name, ", ".join(columns[:4])))
    header = [c.strip() for c in lines[at]]
    rows = []
    for line in lines[at + 1:]:
        if not any(c.strip() for c in line):
            continue
        if len(line) != len(header):
            raise ExportError("%s has a row with %d cells where the header has %d: the file "
                              "may be cut short" % (name, len(line), len(header)))
        rows.append(dict(zip(header, (clean(c) for c in line))))
    return rows


def utc(row):
    """The row's time. Koinly writes the transaction history in UTC and says so."""
    text = row["Date"]
    try:
        return datetime.strptime(text, "%Y-%m-%d %H:%M:%S UTC").replace(tzinfo=timezone.utc)
    except ValueError:
        raise ExportError("a date that is not 'YYYY-MM-DD HH:MM:SS UTC': %r" % text[:40]) from None


def tx_key(tx_hash):
    """0x hashes ignore case. Solana signatures do not: lower-casing one would lose it."""
    return tx_hash.lower() if tx_hash.lower().startswith("0x") else tx_hash


class Transactions:
    """One transaction history export: its rows in the file's order, and by hash."""

    def __init__(self, rows, name="", sha256=""):
        if not rows:
            raise ExportError("%s has no transactions" % (name or "the export"))
        self.rows = rows
        self.name = name
        self.sha256 = sha256
        self.when = [utc(r) for r in rows]
        for r in rows:
            for column in ("Sent Amount", "Received Amount", *COMPUTED):
                num(r[column])
        self.last = max(self.when)
        self.by_hash = {}
        for i, r in enumerate(rows):
            if r["TxHash"]:
                self.by_hash.setdefault(tx_key(r["TxHash"]), []).append(i)

    @classmethod
    def read(cls, path):
        with open(path, "rb") as f:
            data = f.read()
        rows = [{c: r[c] for c in TX_COLUMNS} for r in _table(data, TX_COLUMNS, str(path))]
        return cls(rows, str(path), hashlib.sha256(data).hexdigest())


class Gains:
    """The capital gains export: which lot each sale used, and what Koinly made of it."""

    def __init__(self, rows, zone, name="", sha256=""):
        self.rows = rows
        self.zone = zone
        self.name = name
        self.sha256 = sha256
        self.total = sum((num(r["Gain / loss"]) or ZERO for r in rows), ZERO)
        self.sold = {}
        self.missing = Counter()
        for r in rows:
            key = (r["Asset"], r["Date Acquired"][:16])
            self.sold[key] = self.sold.get(key, ZERO) + (num(r["Amount"]) or ZERO)
            if "missing cost" in r["Notes"].lower():
                self.missing[(r["Asset"], r["Date Sold"][:16])] += 1

    @classmethod
    def read(cls, path, zone):
        with open(path, "rb") as f:
            data = f.read()
        rows = _table(data, GAIN_COLUMNS, str(path))
        return cls(rows, zone, str(path), hashlib.sha256(data).hexdigest())

    def minute(self, when):
        """The gains report has local times, to the minute, and does not name the zone."""
        return when.astimezone(self.zone).strftime("%Y-%m-%d %H:%M")

    def fits(self, transactions):
        """Share of the sales in this report found, at the same minute, in the transactions.

        A wrong zone or a report from another account fails here, before a wrong lot can
        be read as the right one.
        """
        seen = {(r["Sent Currency"], self.minute(w))
                for r, w in zip(transactions.rows, transactions.when) if r["Sent Currency"]}
        sales = [r for r in self.rows if r["Notes"] != "Fee"]
        if not sales:
            return Decimal(1)
        hits = sum((r["Asset"], r["Date Sold"][:16]) in seen for r in sales)
        return Decimal(hits) / len(sales)

    def position_gain(self, asset):
        return sum((num(r["Gain / loss"]) or ZERO for r in self.rows if r["Asset"] == asset), ZERO)


def zone_named(name):
    try:
        return ZoneInfo(name)
    except (ZoneInfoNotFoundError, ValueError):
        raise ExportError("no time zone called %r on this machine" % name) from None
