#!/usr/bin/env python3
"""Plan and check fixes to Koinly's missing cost basis. Reads exports; never talks to Koinly.

    python3 -I tools/koinly/koinly.py plan  --transactions TX.csv --gains GAINS.csv --out DIR
    python3 -I tools/koinly/koinly.py check --plan DIR/plan.json --transactions NEWER.csv --out DIR
"""

import argparse
import json
import os
import shlex
import sys

# -I leaves the script's own folder off the path. Name it, and only it.
sys.path.insert(0, os.path.dirname(os.path.realpath(__file__)))
sys.dont_write_bytecode = True

from kmerge import check, export, page, plan  # noqa: E402


def out_dir(path):
    """The results hold real amounts and hashes, so they never land in a git checkout."""
    path = os.path.realpath(path)
    at = path
    while True:
        if os.path.exists(os.path.join(at, ".git")):
            raise export.ExportError(
                "%s is inside a git checkout (%s). The results hold your real transactions: "
                "choose a folder outside it" % (path, at))
        if os.path.dirname(at) == at:
            break
        at = os.path.dirname(at)
    os.makedirs(path, mode=0o700, exist_ok=True)
    return path


def write(path, text, inputs):
    if os.path.realpath(path) in {os.path.realpath(i) for i in inputs}:
        raise export.ExportError("%s is one of the files being read" % path)
    # Whole or not at all, and readable by this user only.
    part = path + ".part"
    with open(os.open(part, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w", encoding="utf-8") as f:
        f.write(text)
    os.replace(part, path)
    print("wrote", path)


def check_command(folder, transactions):
    """The next command as it can be pasted. Only the name of the new file is left to put in."""
    newer = os.path.join(os.path.dirname(os.path.realpath(transactions)), "NEW-FILE.csv")
    return " ".join(["python3", "-I", *map(shlex.quote, [os.path.realpath(__file__), "check"]),
                     "--plan", shlex.quote(os.path.join(folder, "plan.json")),
                     "--transactions", shlex.quote(newer), "--out", shlex.quote(folder)])


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("plan", help="list the merges, tags and fakes to review")
    p.add_argument("--transactions", required=True, help="Koinly's transaction history CSV")
    p.add_argument("--gains", required=True, help="Koinly's capital gains CSV, downloaded with it")
    p.add_argument("--settings", help="your settings file (JSON); see the README")
    p.add_argument("--out", required=True, help="a folder outside any git checkout")
    c = sub.add_parser("check", help="compare a newer export with the plan")
    c.add_argument("--plan", required=True, help="the plan.json made before")
    c.add_argument("--transactions", required=True, help="a newer transaction history CSV")
    c.add_argument("--out", required=True, help="a folder outside any git checkout")
    args = parser.parse_args(argv)
    try:
        folder = out_dir(args.out)
        if args.command == "plan":
            given = {}
            if args.settings:
                with open(args.settings, encoding="utf-8") as f:
                    given = json.load(f)
            settings = plan.Settings(given)
            result = plan.build(export.Transactions.read(args.transactions),
                                export.Gains.read(args.gains, export.zone_named(settings.time_zone)),
                                settings)
            html, stem = page.plan_page(result, check_command(folder, args.transactions)), "plan"
            inputs = [args.transactions, args.gains]
            t = result["totals"]
            print("; ".join("%s: %d" % (g, x["count"]) for g, x in t["groups"].items())
                  + "; needs a person: %d" % len(result["needs_a_person"]))
        else:
            with open(args.plan, encoding="utf-8") as f:
                made = json.load(f)
            result = check.Checker(made, export.Transactions.read(args.transactions)).run()
            html, stem = page.check_page(result), "check"
            inputs = [args.plan, args.transactions]
            print("%s; %s" % (result["verdict"],
                              "; ".join("%s: %d" % kv for kv in result["counts"].items())))
        write(os.path.join(folder, stem + ".json"), json.dumps(result, indent=1) + "\n", inputs)
        write(os.path.join(folder, stem + ".html"), html, inputs)
        print(result["notice"])
    except (export.ExportError, OSError, json.JSONDecodeError) as problem:
        print("stopped: %s" % problem, file=sys.stderr)
        return 2
    # 1 tells a later helper to stop: a result differs, or something else moved.
    return 1 if result.get("verdict") == "stop_and_look" else 0


if __name__ == "__main__":
    sys.exit(main())
