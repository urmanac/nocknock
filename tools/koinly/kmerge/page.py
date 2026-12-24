"""The two local pages. One file each, no network: the page's own policy forbids any request."""

from __future__ import annotations

import base64
import hashlib
from decimal import Decimal
from html import escape

STYLE = """
:root{color-scheme:light dark;--bg:#f6f6f3;--card:#fff;--ink:#1c1d1a;--soft:#5d6058;--line:#dcddd6;
--ok:#1d6b3f;--stop:#a3341f;--mark:#fff3cf;--accent:#24507a}
@media(prefers-color-scheme:dark){:root{--bg:#161714;--card:#20221e;--ink:#ecede7;--soft:#a5a89d;
--line:#383b34;--ok:#7fcf9f;--stop:#ff9a82;--mark:#453a17;--accent:#9cc4ea}}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--ink);
font:16px/1.5 system-ui,sans-serif}main{max-width:52rem;margin:0 auto;padding:1.5rem 1rem 5rem}
h1{font-size:1.6rem;line-height:1.2;margin:0 0 .5rem;text-wrap:balance}
h2{font-size:1.2rem;margin:2.5rem 0 .25rem}p{margin:.4rem 0;max-width:65ch}
.soft{color:var(--soft)}.small{font-size:.875rem}
.notice{background:var(--mark);border-radius:6px;padding:.75rem 1rem;margin:1rem 0;font-weight:600}
.ok{color:var(--ok)}.stop{color:var(--stop)}
table{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}
th,td{text-align:right;padding:.35rem .5rem;border-bottom:1px solid var(--line);vertical-align:top}
th:first-child,td:first-child{text-align:left;padding-left:0}thead th{font-size:.8rem;color:var(--soft);
font-weight:600}td:not(:first-child){white-space:nowrap}
.wide{overflow-x:auto}
.card{background:var(--card);border:1px solid var(--line);border-radius:8px;padding:.9rem 1rem;margin:.75rem 0}
.card.ticked{border-color:var(--ok)}
.head{display:flex;gap:.75rem;align-items:flex-start}.head label{display:flex;gap:.5rem;align-items:center;
margin-left:auto;white-space:nowrap;cursor:pointer;padding:.15rem 0}
input[type=checkbox]{width:1.25rem;height:1.25rem;accent-color:var(--ok);flex:none}
.when{font-size:1.05rem;font-weight:650}.hash{font:.8rem/1.4 ui-monospace,monospace;overflow-wrap:anywhere;
color:var(--soft);user-select:all}
ul{margin:.3rem 0;padding-left:1.2rem}li{margin:.15rem 0;overflow-wrap:anywhere}
.nums{display:flex;flex-wrap:wrap;gap:.25rem 1.5rem;margin:.5rem 0;font-variant-numeric:tabular-nums}
.nums b{font-weight:650}summary{cursor:pointer;color:var(--accent)}
:focus-visible{outline:2px solid var(--accent);outline-offset:2px}
.bar{position:sticky;top:0;background:var(--bg);border-bottom:1px solid var(--line);padding:.6rem 0;
display:flex;flex-wrap:wrap;gap:.5rem 1rem;align-items:center;z-index:1}
.cmd{font:.85rem/1.5 ui-monospace,monospace;white-space:pre-wrap;overflow-wrap:anywhere;
background:var(--card);border:1px solid var(--line);border-radius:6px;padding:.6rem .75rem;margin:.5rem 0;
user-select:all}
button{font:inherit;padding:.3rem .8rem;border:1px solid var(--line);border-radius:6px;background:var(--card);
color:inherit;cursor:pointer}
@media print{.bar{position:static}button{display:none}}
"""

SCRIPT = """
(function(){
var id=document.body.dataset.plan,key='nocknock-koinly-'+id,boxes=[].slice.call(document.querySelectorAll('input[data-item]')),
say=document.getElementById('ticks'),kept=true,on={};
try{on=JSON.parse(localStorage.getItem(key)||'{}')||{}}catch(e){kept=false}
function ticked(){return boxes.filter(function(b){return b.checked}).map(function(b){return b.dataset.item})}
function show(){boxes.forEach(function(b){b.closest('.card').classList.toggle('ticked',b.checked)});
say.textContent=ticked().length+' of '+boxes.length+' ticked'+(kept?'':'. This browser does not keep the ticks: save them before you close the page.')}
boxes.forEach(function(b){b.checked=on[b.dataset.item]===true;b.addEventListener('change',function(){
var s={};ticked().forEach(function(i){s[i]=true});
try{localStorage.setItem(key,JSON.stringify(s))}catch(e){kept=false}show()})});
document.getElementById('save').addEventListener('click',function(){
var t=JSON.stringify({format:'nocknock-koinly-approval/1',plan_id:id,ticked:ticked()},null,1),
a=document.createElement('a');a.href=URL.createObjectURL(new Blob([t],{type:'application/json'}));
a.download='approved-'+id+'.json';document.body.appendChild(a);a.click();a.remove()});
show()})();
"""

GROUPS = [
    ("merge", "Merges", "Give a pool position the cost Koinly lost. In Koinly, select exactly the "
                        "rows under \u201cSelect\u201d and merge them. Nothing else in the transaction."),
    ("reward", "Rewards to tag", "Tag the row Reward. Where a value is given, enter it too."),
    ("fee_claim", "Pool fees to tag", "Tag the rows Reward. Koinly already has their value."),
    ("fake", "Fake transfers to mark as spam", "Copies of your own transfers, made by someone else "
                                               "to put a false address in your history. Never give "
                                               "them a cost, and never copy an address from them."),
]


def e(text):
    return escape(str(text), quote=True)


def dollars(text):
    amount = Decimal(str(text))
    return ("\u2212" if amount < 0 else "") + "${:,.2f}".format(abs(amount))


def signed(text):
    return ("+" if Decimal(str(text)) > 0 else "") + dollars(text)


def _hash(text):
    return "sha256-" + base64.b64encode(hashlib.sha256(text.encode()).digest()).decode()


def document(title, body, plan_id="", script=""):
    # 'none' for everything: no image, font, frame, form or request can leave this page. The one
    # style and the one script are allowed by their hash, so a token name can never run as code.
    policy = "default-src 'none'; style-src '%s'; base-uri 'none'; form-action 'none'" % _hash(STYLE)
    if script:
        policy += "; script-src '%s'" % _hash(script)
    return ("<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">"
            "<meta http-equiv=\"Content-Security-Policy\" content=\"%s\">"
            "<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">"
            "<meta name=\"referrer\" content=\"no-referrer\"><title>%s</title><style>%s</style></head>"
            "<body data-plan=\"%s\"><main>%s</main>%s</body></html>\n" % (
                e(policy), e(title), STYLE, e(plan_id), body,
                "<script>%s</script>" % script if script else ""))


def row_text(ref, short=True):
    r = ref["koinly"] if "koinly" in ref else ref
    parts = []
    if r.get("Sent Currency"):
        parts.append("OUT %s %s" % (r.get("Sent Amount", ""), name(r["Sent Currency"], short)))
    if r.get("Received Currency"):
        parts.append("IN %s %s" % (r.get("Received Amount", ""), name(r["Received Currency"], short)))
    text = " \u2192 ".join(parts)
    if r.get("Tag"):
        text += " [%s]" % r["Tag"]
    worth = r.get("Net Value (USD)")
    if worth and worth not in ("0.0", "0.00", "0"):
        text += " (%s)" % dollars(worth)
    return text


def name(asset, short):
    return asset[:20] + "\u2026" + asset[-10:] if short and len(asset) > 40 else asset


def rows_table(rows):
    """Rows with Koinly's own column names, for the exact comparison."""
    out = []
    for r in rows:
        r = r.get("koinly", r)
        out.append("<li>%s</li>" % "; ".join("%s: %s" % (e(k), e(v)) for k, v in r.items()
                                             if k not in ("TxHash",)))
    return "<ul class=\"small\">%s</ul>" % "".join(out)


def card(item):
    x = item["expect"]
    merged = item["state"] != "to_do"
    lines = ["<article class=\"card\"><div class=\"head\"><div><div class=\"when\">%s</div>"
             "<div>%s</div></div><label>%s</label></div>" % (
                 e(item["date_people"]), e(item["title"]),
                 # Never offered again: a later helper must not merge it a second time.
                 "<input type=\"checkbox\" checked disabled> Merged" if merged else
                 "<input type=\"checkbox\" data-item=\"%s\"> Reviewed" % e(item["id"]))]
    lines.append("<div class=\"hash\">%s</div>" % e(item["tx_hash"]))
    if merged:
        lines.append("<p class=\"ok\"><b>You already merged this one.</b> It waits for the check. "
                     "Do not merge it again.</p>")
    for note in item["notes"]:
        lines.append("<p><b>%s</b></p>" % e(note))
    chosen = []
    for ref in item["action"]["select"]:
        enter = ref.get("enter_value_usd")
        chosen.append("<li>%s%s</li>" % (
            e(row_text(ref)), " \u2014 <b>enter the value %s</b>" % e(dollars(enter)) if enter else ""))
    lines.append("<div>%s</div><ul>%s</ul>" % (
        {"merge": "Select:", "tag": "Tag Reward:", "mark_spam": "Mark as spam:"}[item["action"]["kind"]],
        "".join(chosen)))
    if item["leave_alone"]:
        lines.append("<div class=\"soft\">Leave alone:</div><ul class=\"soft small\">%s</ul>" % "".join(
            "<li>%s: %s</li>" % (e(row_text(r)), e(r["reason"])) for r in item["leave_alone"]))
    nums = []
    if item["group"] == "merge":
        if "position_cost_usd" in x:
            nums.append("Cost carried over: <b>%s</b>" % e(dollars(x["position_cost_usd"])))
        else:
            nums.append("Proceeds: <b>%s</b>" % e(dollars(x["proceeds_usd"])))
        nums.append("Gain on the position: %s today, <b>%s after</b>" % (
            e(dollars(x["position_gain_today_usd"])), e(dollars(x["position_gain_after_usd"]))))
        if "position_gain_after_all_usd" in x:
            nums.append("<b>%s</b> with every merge on it" % e(dollars(x["position_gain_after_all_usd"])))
    elif "income_added_usd" in x:
        nums.append("Income: <b>%s</b>" % e(signed(x["income_added_usd"])))
        if x["gain_change_usd"] not in ("0.00", "-0.00"):
            nums.append("Later gains: <b>%s</b>" % e(signed(x["gain_change_usd"])))
    if nums:
        lines.append("<div class=\"nums\">%s</div>" % "".join("<span>%s</span>" % n for n in nums))
    lines.append("<details class=\"small\"><summary>Why, and the full rows</summary><ul>%s</ul>"
                 "<p>UTC: %s</p>%s</details></article>" % (
                     "".join("<li>%s</li>" % e(a) for a in item["assumptions"]), e(item["date_utc"]),
                     rows_table(item["action"]["select"])))
    return "".join(lines)


def plan_page(plan, check_command):
    """`check_command` is the whole next command. It is on the page only: plan.json has no path of it."""
    t = plan["totals"]
    out = ["<h1>Koinly fixes to review</h1><p class=\"notice\">%s</p>" % e(plan["notice"])]
    merged = [x for x in plan["items"] if x["state"] != "to_do"]
    waiting = [x for x in plan["items"] if x["group"] == "merge" and x["state"] == "to_do"]
    if merged and waiting:
        out.append("<p><b>Next:</b> download the transaction history from Koinly again and check it with "
                   "the command below. Only if the merge you made shows the expected numbers, go on with "
                   "the other %d, in the order below.</p>" % len(waiting))
    else:
        out.append("<p><b>After your first change in Koinly:</b> download the transaction history again "
                   "and check it with this command before you go on.</p>")
    out.append("<p class=\"soft small\">In Terminal. Put the name of the file you downloaded in place of "
               "NEW-FILE.csv.</p><pre class=\"cmd\">%s</pre>" % e(check_command))
    out.append("<div class=\"wide\"><table><thead><tr><th>What</th><th>Items</th><th>Capital gain</th>"
               "<th>Income</th></tr></thead><tbody>")
    for key, title, _ in GROUPS:
        g = t["groups"][key]
        out.append("<tr><td>%s</td><td>%d</td><td>%s</td><td>%s</td></tr>" % (
            e(title), g["count"], e(signed(g["gain_change_usd"])), e(signed(g["income_added_usd"]))))
    out.append("<tr><td><b>Capital gain in Koinly: today, then after all of it</b></td><td></td>"
               "<td>%s<br><b>%s</b></td><td><b>%s</b></td></tr></tbody></table></div>" % (
                   e(dollars(t["capital_gain_today_usd"])), e(dollars(t["capital_gain_after_usd"])),
                   e(signed(t["income_added_usd"]))))
    out.append("<p class=\"soft small\">Expected numbers, not tax advice and not a tax calculation. "
               "Koinly's own result is the one that counts.</p>")
    held = [p for p in plan["needs_a_person"] if p["gain_effect_if_merged_usd"]]
    if held:
        out.append("<p>%d more pool transactions need your decision first and are <b>not</b> in these "
                   "totals. Merged whole, they would move the gain by %s.</p>" % (
                       len(held), e(signed(t["needs_a_person_gain_effect_usd"]))))
    out.append("<div class=\"bar\"><b id=\"ticks\" aria-live=\"polite\"></b>"
               "<button id=\"save\" type=\"button\">Save my ticks to a file</button>"
               "<span class=\"soft small\">Ticks stay in this browser. Nothing is sent.</span></div>")
    for key, title, lead in GROUPS:
        mine = [x for x in plan["items"] if x["group"] == key]
        if mine:
            out.append("<section><h2>%s (%d)</h2><p class=\"soft\">%s</p>%s</section>" % (
                e(title), len(mine), e(lead), "".join(map(card, mine))))
    out.append("<h2>Needs a person (%d)</h2><p class=\"soft\">These do not fit a rule exactly. The "
               "tool proposes nothing for them, and there is nothing to tick.</p>"
               % len(plan["needs_a_person"]))
    main = [p for p in plan["needs_a_person"] if p["kind"] != "pool"]
    pool = [p for p in plan["needs_a_person"] if p["kind"] == "pool"]
    out += map(person, main)
    if pool:
        out.append("<details class=\"card\"><summary>%d transactions that look like a pool and have no "
                   "position token</summary>%s</details>" % (len(pool), "".join(map(person, pool))))
    single = plan["not_covered"]["single_untagged_rows"]
    out.append("<p class=\"soft small\">Not looked at: %d single untagged deposits (%s) and %d single "
               "untagged withdrawals (%s). They may be ordinary transfers.</p>" % (
                   single["in"]["count"], e(dollars(single["in"]["value_usd"])),
                   single["out"]["count"], e(dollars(single["out"]["value_usd"]))))
    if plan["already_merged_not_in_this_plan"]:
        out.append("<p class=\"small\">The settings say you merged these, and this export has no merge "
                   "for them. Either Koinly already shows their cost, or the hash is mistyped:</p>"
                   "<ul class=\"hash\">%s</ul>" % "".join(
                       "<li>%s</li>" % e(h) for h in plan["already_merged_not_in_this_plan"]))
    s = plan["source"]["transactions"]
    out.append("<p class=\"soft small\">Made from an export of %d rows that ends %s. Plan %s.</p>" % (
        s["rows"], e(s["last_row_utc"]), e(plan["plan_id"])))
    return document("Koinly fixes to review", "".join(out), plan["plan_id"], SCRIPT)


def person(p):
    effect = p["gain_effect_if_merged_usd"]
    return ("<article class=\"card\"><div class=\"when\">%s</div><div class=\"hash\">%s</div><ul>%s</ul>"
            "<ul class=\"soft small\">%s</ul>%s</article>" % (
                e(p["date_people"]), e(p["tx_hash"]),
                "".join("<li>%s</li>" % e(r) for r in p["reasons"]),
                "".join("<li>%s</li>" % e(row_text(r)) for r in p["rows"]),
                "<p class=\"small\">If every untagged row were merged, the gain would move by %s.</p>"
                % e(signed(effect)) if effect else ""))


NOT_SHOWN = "said_merged_not_shown"
RESULTS = [
    (NOT_SHOWN, "You merged it, and this export does not show it"),
    ("done_but_different", "Done, but different"),
    ("done_as_expected", "Done as expected"),
    ("not_done", "Not done yet"),
]


def check_page(check):
    c = check["counts"]
    good = check["verdict"] == "as_expected"
    done = c["done_as_expected"] + c["done_but_different"]
    # The merge that is not there yet, and nothing else wrong.
    absent = c[NOT_SHOWN] and not (c["done_but_different"] or c["not_explained"]
                                   or any(not a["adds_up"] for a in check["recalculated_by_asset"]))
    headline = ("Stop: this export does not show a merge you made" if absent else
                "Stop and look before you change anything else" if not good else
                "Everything done so far came out as expected" if done else
                "Nothing from the plan is done yet, and nothing else changed")
    out = ["<h1 class=\"%s\">%s</h1><p class=\"notice\">%s</p>" % (
        "ok" if good else "stop", e(headline), e(check["notice"]))]
    out.append("<div class=\"wide\"><table><tbody>%s</tbody></table></div>" % "".join(
        "<tr><td>%s</td><td><b>%d</b></td></tr>" % (e(label), c[key]) for key, label in RESULTS + [
            ("not_explained", "Other rows that changed, not explained"),
            ("recalculated", "Later sales that Koinly worked out again"),
            ("new", "New rows since the first export")]))
    for key, label in RESULTS[:3]:
        mine = [i for i in check["items"] if i["result"] == key]
        if mine and key == NOT_SHOWN:
            out.append("<h2 class=\"stop\">%s (%d)</h2>" % (e(label), len(mine)))
            if check["source"]["transactions"]["same_file_as_the_plan"]:
                out.append("<p><b>This is the same file the plan was made from.</b> Download a new one.</p>")
            out.append("<p>You said you merged %s, but this export does not show it. Koinly may still be "
                       "calculating, or the merge did not save. Look at it in Koinly, wait until it has "
                       "finished, download the transaction history again and run the same check. Merge "
                       "nothing else until then.</p>%s" % (
                           "this one" if len(mine) == 1 else "these", "".join(map(result_card, mine))))
            continue
        if mine:
            out.append("<h2>%s (%d)</h2>%s" % (e(label), len(mine), "".join(map(result_card, mine))))
    odd = check["not_explained"]
    out.append("<h2>Other rows that changed, not explained (%d)</h2>" % len(odd))
    out.append("<p class=\"soft\">%s</p>" % ("None." if not odd else "The plan does not explain these. "
               "Look at each one in Koinly: it may be a wrong click, or a new sync."))
    out += [change_card(r) for r in odd]
    if check["recalculated_by_asset"]:
        out.append("<h2>Koinly's recalculation</h2><p class=\"soft\">%s</p>" % e(check["how_told_apart"]))
        out.append("<div class=\"wide\"><table><thead><tr><th>Asset</th><th>Sales</th><th>Cost moved</th>"
                   "<th>Explained by the plan</th><th>Adds up</th></tr></thead><tbody>%s</tbody></table></div>"
                   % "".join("<tr><td>%s</td><td>%d</td><td>%s</td><td>%s</td><td class=\"%s\">%s</td></tr>" % (
                       e(name(a["asset"], True)), a["rows"], e(signed(a["cost_moved_usd"])),
                       e(signed(a["cost_explained_usd"])), "ok" if a["adds_up"] else "stop",
                       "yes" if a["adds_up"] else "<b>no</b>") for a in check["recalculated_by_asset"]))
        if check["recalculated"]:
            out.append("<details><summary>Every one of these rows</summary>%s</details>"
                       % "".join(map(change_card, check["recalculated"])))
    if check["new"]:
        out.append("<h2>New since the first export (%d)</h2><p class=\"soft\">Not errors. Make a new plan "
                   "to cover them.</p><details><summary>Show</summary><ul class=\"small\">%s</ul></details>" % (
                       len(check["new"]), "".join("<li>%s: %s</li>" % (
                           e(r["date_utc"]), e(row_text(r["after"]))) for r in check["new"])))
    waiting = [i for i in check["items"] if i["result"] == "not_done"]
    if waiting:
        out.append("<h2>Not done yet (%d)</h2><details><summary>Show</summary><ul class=\"small\">%s</ul>"
                   "</details>" % (len(waiting), "".join("<li>%s: %s</li>" % (
                       e(i["date_people"]), e(i["title"])) for i in waiting)))
    return document("Koinly check", "".join(out))


def result_card(i):
    found = "".join("<li>%s: expected %s, found <b>%s</b></li>" % (
        e(d["what"]), e(d["expected"]), e(d["found"])) for d in i["differs"])
    nums = "".join("<li>%s: expected %s, found %s</li>" % (
        e(k), e(dollars(v["expected_usd"])), e(dollars(v["found_usd"]))) for k, v in i["numbers"].items() if k not in {d["what"] for d in i["differs"]})
    return ("<article class=\"card\"><div class=\"when\">%s</div><div>%s</div><div class=\"hash\">%s</div>"
            "%s%s</article>" % (e(i["date_people"]), e(i["title"]), e(i["tx_hash"]),
                                "<ul class=\"stop\">%s</ul>" % found if found else "",
                                "<ul class=\"small soft\">%s</ul>" % nums if nums else ""))


def change_card(r):
    changed = "".join("<li>%s: %s \u2192 <b>%s</b></li>" % (
        e(c["column"]), e(c["before"] or "blank"), e(c["after"] or "blank")) for c in r["changed"])
    return ("<article class=\"card\"><div class=\"when\">%s</div><div class=\"hash\">%s</div><div>%s</div>"
            "%s%s</article>" % (e(r["date_utc"]), e(r["tx_hash"] or "no hash"),
                                e(row_text(r["before"] or r["after"])),
                                "<p class=\"stop\">%s</p>" % e(r["why"]) if r["why"] else "",
                                "<ul class=\"small\">%s</ul>" % changed if changed else ""))
