#!/usr/bin/env python3
from __future__ import annotations

import argparse
import http.server
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import webbrowser
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REPO_NAME = "SYRUP"
DEFAULT_PORT = int(os.environ.get("BOARD_PORT", "7878"))

DEFAULT_STATUS_RULES: dict[str, list[str]] = {
    "untriaged": ["needs-info", "fixed", "done", "wontfix", "duplicate", "cannot-reproduce", "obsolete"],
    "needs-info": ["untriaged", "deferred", "open"],
    "deferred": ["untriaged", "needs-info", "open"],
    "in-progress": ["open", "testing"],
    "testing": ["in-progress"],
    "fixed": ["open", "in-progress", "testing"],
    "done": ["open", "in-progress", "testing"],
    "wontfix": ["untriaged", "needs-info", "deferred", "open", "in-progress", "testing"],
    "duplicate": ["untriaged", "needs-info", "deferred", "open"],
    "cannot-reproduce": ["untriaged", "needs-info", "deferred", "open"],
    "obsolete": ["untriaged", "needs-info", "deferred", "open"],
}

CLOSING_STATUSES = {"done", "fixed", "wontfix", "duplicate", "cannot-reproduce", "obsolete"}


class IssuectlError(Exception):
    pass


def find_issuectl() -> str:
    exe = os.environ.get("ISSUECTL") or shutil.which("issuectl")
    if not exe:
        raise IssuectlError(
            "issuectl is not on PATH. Install it: brew install jarimustonen/issuectl/issuectl "
            "(or: cargo install issuectl)."
        )
    return exe


def owner_slug() -> str:
    who = subprocess.run(
        ["git", "config", "user.name"], cwd=ROOT, capture_output=True, text=True
    ).stdout.strip()
    return "-".join(who.lower().split()) or "owner"


def load_issues() -> list[dict]:
    exe = find_issuectl()
    r = subprocess.run(
        [exe, "--json", "ls", "--all"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    if r.returncode:
        raise IssuectlError(f"issuectl ls: {(r.stderr or r.stdout).strip()[-500:]}")
    try:
        data = json.loads(r.stdout)["data"]
    except (ValueError, KeyError) as exc:
        raise IssuectlError(f"Unexpected issuectl JSON output: {exc}") from exc

    out = []
    for i in data:
        extra = i.get("extra") or {}
        out.append(
            {
                "slug": i["slug"],
                "title": i.get("title") or i["slug"],
                "type": i.get("type") or "",
                "status": i.get("status") or "",
                "priority": i.get("priority") or "normal",
                "epic": i.get("epic") or "",
                "parent": extra.get("parent") or "",
                "labels": i.get("labels") or [],
                "blockedBy": [b.lstrip("@") for b in i.get("blocked_by") or []],
                "related": [b.lstrip("@") for b in i.get("related") or []],
                "assignee": i.get("assignee") or "",
                "created": i.get("created") or "",
                "updated": i.get("updated") or "",
                "closed": i.get("closed") or "",
                "body": i.get("body") or "",
            }
        )
    return out


def signature() -> tuple[int, float]:
    n, newest = 0, 0.0
    issues_dir = ROOT / "issues"
    if issues_dir.is_dir():
        for p in issues_dir.glob("**/item.md"):
            n += 1
            try:
                newest = max(newest, p.stat().st_mtime)
            except OSError:
                pass
    return n, newest


def validate_slug(slug: str) -> Path:
    if not slug or "/" in slug or "\\" in slug or ".." in slug:
        raise IssuectlError(f"Invalid slug: {slug}")
    issue_dir = ROOT / "issues" / slug
    if not issue_dir.is_dir():
        raise IssuectlError(f"Issue directory not found: {issue_dir}")
    return issue_dir


def get_issue_info(slug: str) -> tuple[str, str]:
    item_path = validate_slug(slug) / "item.md"
    if not item_path.is_file():
        raise IssuectlError(f"Issue file not found: {item_path}")
    status, itype = "open", "task"
    text = item_path.read_text(encoding="utf-8", errors="replace")
    if text.startswith("---"):
        parts = text.split("---", 2)
        if len(parts) >= 3:
            for line in parts[1].splitlines():
                s = line.strip()
                if s.startswith("status:"):
                    status = s.split(":", 1)[1].strip()
                elif s.startswith("type:"):
                    itype = s.split(":", 1)[1].strip()
    return status, itype


def load_transition_rules() -> dict[str, list[str]]:
    rules = dict(DEFAULT_STATUS_RULES)
    p = ROOT / ".issuectl" / "transitions.yaml"
    if p.is_file():
        curr_status = None
        for line in p.read_text(encoding="utf-8", errors="replace").splitlines():
            s = line.strip()
            if not s or s.startswith("#") or s.startswith("version:") or s.startswith("status_rules:"):
                continue
            if s.endswith(":"):
                curr_status = s[:-1].strip()
            elif curr_status and "allowed_from:" in s:
                val = s.split("allowed_from:", 1)[1].strip()
                if val.startswith("[") and val.endswith("]"):
                    rules[curr_status] = [x.strip() for x in val[1:-1].split(",") if x.strip()]
    return rules


def find_transition_path(
    src: str, dst: str, rules: dict[str, list[str]], itype: str = "task"
) -> list[str] | None:
    if src == dst:
        return [src]
    invalid = {"done"} if itype == "bug" else {"fixed", "cannot-reproduce"}
    all_statuses = (set(rules.keys()) | {src, dst, "open"}) - invalid
    for srcs in rules.values():
        all_statuses.update(s for s in srcs if s not in invalid)
    all_statuses |= {src, dst}

    graph: dict[str, set[str]] = {s: set() for s in all_statuses}
    for dest_s, allowed_srcs in rules.items():
        if dest_s in invalid and dest_s != dst:
            continue
        for s in allowed_srcs:
            if s in invalid and s != src:
                continue
            if s in graph:
                graph[s].add(dest_s)
    for s in all_statuses:
        if s != "open" and "open" in graph:
            graph[s].add("open")

    queue = [[src]]
    visited = {src}
    while queue:
        path = queue.pop(0)
        curr = path[-1]
        neighbors = list(graph.get(curr, []))
        if dst not in CLOSING_STATUSES:
            neighbors.sort(key=lambda n: (1 if n in CLOSING_STATUSES else 0, n))
        for nxt in neighbors:
            if nxt == dst:
                return path + [nxt]
            if nxt not in visited:
                visited.add(nxt)
                queue.append(path + [nxt])
    return None


def move_issue(slug: str, new_status: str) -> None:
    validate_slug(slug)
    exe = find_issuectl()
    curr_status, itype = get_issue_info(slug)

    if itype == "bug":
        if new_status == "done":
            new_status = "fixed"
    else:
        if new_status == "fixed":
            new_status = "done"
        elif new_status == "cannot-reproduce":
            new_status = "wontfix"

    if curr_status == new_status:
        return

    r = subprocess.run(
        [exe, "update", slug, "--status", new_status],
        cwd=ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    if r.returncode == 0:
        return

    path = find_transition_path(curr_status, new_status, load_transition_rules(), itype)
    if not path or len(path) <= 1:
        raise IssuectlError(f"issuectl update: {(r.stderr or r.stdout).strip()[-500:]}")
    for step in path[1:]:
        r = subprocess.run(
            [exe, "update", slug, "--status", step],
            cwd=ROOT,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
        if r.returncode != 0:
            raise IssuectlError(f"issuectl update to {step}: {(r.stderr or r.stdout).strip()[-500:]}")


def add_comment(slug: str, text: str) -> None:
    validate_slug(slug)
    if not text.strip():
        raise IssuectlError("The comment is empty.")
    exe = find_issuectl()
    r = subprocess.run(
        [exe, "note", slug, "--as", owner_slug(), "--stdin"],
        cwd=ROOT,
        input=text,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    if r.returncode != 0:
        raise IssuectlError(f"issuectl note: {(r.stderr or r.stdout).strip()[-500:]}")


def delete_issue(slug: str) -> None:
    issue_dir = validate_slug(slug)
    exe = find_issuectl()
    for item in load_issues():
        other = item["slug"]
        if other == slug:
            continue
        if slug in item.get("blockedBy", []):
            subprocess.run([exe, "update", other, "--remove-blocked-by", slug], cwd=ROOT, capture_output=True)
        if slug in item.get("related", []):
            subprocess.run([exe, "update", other, "--remove-related", slug], cwd=ROOT, capture_output=True)
        if item.get("epic") == slug:
            subprocess.run([exe, "update", other, "--no-epic"], cwd=ROOT, capture_output=True)
        if item.get("parent") == slug:
            subprocess.run([exe, "update", other, "--clear-field", "parent"], cwd=ROOT, capture_output=True)
    shutil.rmtree(issue_dir)


PAGE_BOARD = r"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>SYRUP Studio Board</title>
<style>
:root{
  --bg:#0c0f14;--panel:#131822;--col:#10141c;--card:#181f2c;--ink:#e7edf7;--muted:#8c98ad;--line:#252f40;
  --accent:#38bdf8;--open:#64748b;--prog:#f59e0b;--test:#a78bfa;--done:#34d399;--other:#f472b6;
  --block:#f87171;--danger:#e11d48;--q:#f472b6
}
@media (prefers-color-scheme:light){:root{
  --bg:#f2f5f9;--panel:#ffffff;--col:#e7ecf3;--card:#ffffff;--ink:#141b26;--muted:#5b677d;--line:#d4dce8;
  --accent:#0284c7;--open:#64748b;--prog:#d97706;--test:#7c3aed;--done:#059669;--other:#db2777;
  --block:#dc2626;--danger:#dc2626;--q:#db2777
}}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--ink);font:13.5px/1.45 system-ui,-apple-system,"Segoe UI",sans-serif;height:100vh;display:flex;flex-direction:column}
header{display:flex;flex-wrap:wrap;gap:8px;align-items:center;padding:10px 16px;background:var(--panel);border-bottom:1px solid var(--line)}
.brand{display:flex;align-items:center;gap:8px;margin-right:6px}
.dot{width:10px;height:10px;border-radius:99px;background:var(--accent);box-shadow:0 0 10px var(--accent)}
header h1{font-size:15px;letter-spacing:.04em;margin:0;font-weight:700}
select,input,button{font:inherit;padding:5px 9px;border:1px solid var(--line);border-radius:7px;background:var(--bg);color:var(--ink)}
select{max-width:190px}input{min-width:180px;flex:1;max-width:300px}button{cursor:pointer}
.subbar{display:flex;flex-wrap:wrap;gap:6px;align-items:center;padding:7px 16px;background:var(--panel);border-bottom:1px solid var(--line)}
.pill{font-size:12px;padding:3px 10px;border-radius:99px;border:1px solid var(--line);background:transparent;color:var(--muted);cursor:pointer}
.pill:hover{border-color:var(--accent);color:var(--ink)}
.pill.on{background:var(--accent);border-color:var(--accent);color:#09101a;font-weight:600}
label.chk{display:flex;gap:5px;align-items:center;color:var(--muted);font-size:12.5px}
label.chk input{min-width:0;flex:none;padding:0;margin:0}
#qlink{display:inline-flex;align-items:center;gap:6px;font-size:12.5px;font-weight:600;text-decoration:none;color:var(--accent);border:1px solid var(--accent);border-radius:99px;padding:4px 12px}
#qlink:hover{background:var(--accent);color:#09101a}
#qbadge{background:var(--q);color:#fff;font-size:11px;padding:0 6px;border-radius:99px;display:none}
#status{margin-left:auto;font-size:12px;color:var(--muted)}#status.bad{color:var(--block)}
#board{flex:1;display:flex;gap:12px;padding:12px 16px;overflow-x:auto;align-items:stretch;min-height:0}
.col{flex:1 0 265px;max-width:380px;background:var(--col);border:1px solid var(--line);border-radius:11px;display:flex;flex-direction:column;min-height:0;border-top:4px solid var(--open)}
.col.drag-over{outline:2px dashed var(--accent);outline-offset:-3px}
.col h2{font-size:12.5px;text-transform:uppercase;letter-spacing:.05em;margin:0;padding:10px 12px 6px;display:flex;justify-content:space-between;color:var(--muted)}
.col h2 span:first-child{color:var(--ink)}
.cards{overflow-y:auto;padding:4px 8px 10px;flex:1}
.card{background:var(--card);border:1px solid var(--line);border-radius:9px;padding:9px 10px;margin:6px 0;cursor:grab;border-left:4px solid var(--open);user-select:none;transition:border-color .12s,opacity .12s}
.card:hover{border-color:var(--accent)}
.card.dragging{opacity:.35}
.card .t{font-weight:500;overflow-wrap:anywhere}
.card .m{margin-top:6px;display:flex;flex-wrap:wrap;gap:4px;align-items:center;font-size:11px;color:var(--muted)}
.chip{padding:1px 6px;border-radius:99px;border:1px solid var(--line);white-space:nowrap}
.chip.high{color:#fff;background:var(--block);border-color:var(--block)}
.chip.low{opacity:.65}
.chip.blk{color:var(--block);border-color:var(--block)}
.chip.qchip{color:var(--q);border-color:var(--q);font-weight:600}
.more{color:var(--muted);font-size:12px;padding:6px 4px}
#detail{position:fixed;top:0;right:0;bottom:0;width:min(540px,100vw);background:var(--panel);border-left:1px solid var(--line);box-shadow:-12px 0 32px #0006;padding:16px 18px;overflow-y:auto;display:none;z-index:10}
.detail-header{display:flex;justify-content:space-between;align-items:center;margin-bottom:12px;padding-bottom:10px;border-bottom:1px solid var(--line)}
.detail-actions{display:flex;gap:8px;align-items:center}
.btn-delete{background:var(--danger);color:#fff;border:1px solid var(--danger);border-radius:7px;padding:5px 12px;font-size:12.5px;font-weight:600}
.btn-delete:disabled,.status-dropdown:disabled{opacity:.4;cursor:not-allowed}
.status-dropdown{max-width:none;width:100%;font-weight:500}
#detail h2{font-size:17px;margin:4px 0 10px;overflow-wrap:anywhere}
dl{display:grid;grid-template-columns:100px 1fr;gap:8px 10px;font-size:13px;align-items:center}
dt{color:var(--muted)}dd{margin:0;overflow-wrap:anywhere}
a{color:var(--accent);cursor:pointer}a:hover{text-decoration:underline}
pre{white-space:pre-wrap;overflow-wrap:anywhere;background:var(--bg);border:1px solid var(--line);border-radius:8px;padding:10px 12px;font:12.5px/1.45 ui-monospace,Menlo,Consolas,monospace;margin-top:14px}
.reply-box{display:flex;flex-direction:column;gap:6px;align-items:flex-end;margin-top:12px}
.reply{width:100%;resize:vertical;background:var(--bg);color:var(--ink);border:1px solid var(--line);border-radius:8px;padding:8px 10px;font:13px/1.4 system-ui,-apple-system,"Segoe UI",sans-serif}
code{font:12px ui-monospace,Menlo,Consolas,monospace;color:var(--muted)}
</style></head><body>
<header>
  <div class="brand"><span class="dot"></span><h1>SYRUP</h1></div>
  <a id="qlink" href="/questions">Questions <span id="qbadge">0</span></a>
  <select id="epic"></select><select id="type"></select><select id="label"></select>
  <input id="q" type="search" placeholder="Search title, slug or body">
  <label class="chk"><input type="checkbox" id="hideWrap" checked> hide epics &amp; stories</label>
  <span id="status"></span>
</header>
<div class="subbar" id="subbar"></div>
<div id="board"></div><aside id="detail"></aside>
<script id="seed" type="application/json">__SEED__</script>
<script>
const ME = "__ME__";
const SUBSYSTEMS = ['dsp', 'vst3', 'clap', 'au', 'gui', 'rt-safety', 'midi', 'host'];
const COLUMNS = [
  {id: 'open', title: 'Open', color: 'var(--open)', statuses: ['open'], defaultStatus: 'open'},
  {id: 'prog', title: 'In progress', color: 'var(--prog)', statuses: ['in-progress'], defaultStatus: 'in-progress'},
  {id: 'test', title: 'Testing', color: 'var(--test)', statuses: ['testing'], defaultStatus: 'testing'},
  {id: 'done', title: 'Closed', color: 'var(--done)', statuses: ['done', 'fixed', 'wontfix', 'duplicate', 'cannot-reproduce', 'obsolete'], defaultStatus: 'done'},
  {id: 'other', title: 'Triage', color: 'var(--other)', statuses: null, defaultStatus: 'untriaged'},
];
const CLOSED = ['done', 'fixed', 'wontfix', 'duplicate', 'cannot-reproduce', 'obsolete'];
const RANK = {high: 0, normal: 1, low: 2};
const SHOWN = 60;
const $ = id => document.getElementById(id);
function h(tag, attrs, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (k === 'class') e.className = v;
    else if (k.startsWith('on')) e[k] = v;
    else if (typeof v === 'boolean') { if (v) e.setAttribute(k, ''); }
    else if (v != null && v !== false) e.setAttribute(k, v);
  }
  for (const k of kids.flat()) if (k != null) e.append(k.nodeType ? k : document.createTextNode(k));
  return e;
}
let ISSUES = [], BY = {}, current = null, expanded = {}, activeSub = '', isDragging = false, draggedSlug = null;
const STATIC = location.protocol === 'file:';
if (STATIC && $('qlink')) $('qlink').remove();

function pendingBody(body) {
  body = body || '';
  let at = -1, m;
  const re = new RegExp('(^|\\n)###[^\\n]*@' + ME + '[^\\n]*', 'g');
  while ((m = re.exec(body))) at = m.index + m[0].length;
  return at < 0 ? body : body.slice(at);
}
function hasOpenQuestions(i) {
  if (CLOSED.includes(i.status)) return false;
  const p = pendingBody(i.body);
  return p.includes('❓') && !/(?:^|\n)(?:Answered\b|##\s*Decided\b)/.test(p);
}
function colOf(i) {
  for (const c of COLUMNS) if (c.statuses && c.statuses.includes(i.status)) return c;
  return COLUMNS[COLUMNS.length - 1];
}
const isOpenStatus = s => !CLOSED.includes(s);
const epicTitle = s => (BY[s] ? BY[s].title : s);
const blockedNow = i => i.blockedBy.some(b => BY[b] && isOpenStatus(BY[b].status));

function getStatusOptions(type) {
  const closed = type === 'bug'
    ? [{value:'fixed',label:'Fixed'},{value:'wontfix',label:"Won't fix"},{value:'duplicate',label:'Duplicate'},{value:'cannot-reproduce',label:'Cannot reproduce'},{value:'obsolete',label:'Obsolete'}]
    : [{value:'done',label:'Done'},{value:'wontfix',label:"Won't fix"},{value:'duplicate',label:'Duplicate'},{value:'obsolete',label:'Obsolete'}];
  return [
    {group:'Active', options:[{value:'open',label:'Open'},{value:'in-progress',label:'In progress'},{value:'testing',label:'Testing'}]},
    {group:'Closed', options:closed},
    {group:'Triage', options:[{value:'untriaged',label:'Untriaged'},{value:'needs-info',label:'Needs info'},{value:'deferred',label:'Deferred'}]}
  ];
}
function renderSubbar() {
  const btns = [h('button', {class:'pill' + (!activeSub ? ' on' : ''), onclick: () => { activeSub = ''; expanded = {}; renderSubbar(); render(); }}, 'All subsystems')];
  for (const s of SUBSYSTEMS) {
    btns.push(h('button', {class:'pill' + (activeSub === s ? ' on' : ''), onclick: () => { activeSub = activeSub === s ? '' : s; expanded = {}; renderSubbar(); render(); }}, s));
  }
  $('subbar').replaceChildren(...btns);
}
function fill(sel, first, values, fmt) {
  const old = sel.value;
  sel.replaceChildren(h('option', {value: ''}, first), ...values.map(v => h('option', {value: v}, fmt ? fmt(v) : v)));
  sel.value = values.includes(old) ? old : '';
}
function filters() {
  fill($('epic'), 'All epics', [...new Set(ISSUES.map(i => i.epic).filter(Boolean))].sort((a, b) => epicTitle(a).localeCompare(epicTitle(b))), epicTitle);
  fill($('type'), 'All types', [...new Set(ISSUES.map(i => i.type).filter(Boolean))].sort());
  fill($('label'), 'Any label', [...new Set(ISSUES.flatMap(i => i.labels))].sort());
}
function visible() {
  const q = $('q').value.trim().toLowerCase(), e = $('epic').value, t = $('type').value, l = $('label').value, wrap = $('hideWrap').checked;
  return ISSUES.filter(i => (!e || i.epic === e || i.slug === e)
    && (!t || i.type === t)
    && (!l || i.labels.includes(l))
    && (!activeSub || i.labels.includes(activeSub))
    && !(wrap && (i.type === 'epic' || i.type === 'story') && !t)
    && (!q || (i.slug + ' ' + i.title + ' ' + i.body).toLowerCase().includes(q)));
}
function card(i, color) {
  const meta = [h('span', {class: 'chip'}, i.type)];
  if (i.priority !== 'normal') meta.push(h('span', {class: 'chip ' + i.priority}, i.priority));
  if (blockedNow(i)) meta.push(h('span', {class: 'chip blk'}, 'blocked'));
  if (hasOpenQuestions(i)) meta.push(h('span', {class: 'chip qchip'}, '❓ needs answer'));
  if (i.status !== colOf(i).statuses?.[0] && i.status !== 'done') meta.push(h('span', {class: 'chip'}, i.status));
  for (const lbl of i.labels.slice(0, 3)) meta.push(h('span', {class: 'chip'}, lbl));
  const el = h('div', {
    class: 'card',
    draggable: STATIC ? 'false' : 'true',
    onclick: () => { if (!isDragging) open(i.slug); },
    ondragstart: (e) => {
      if (STATIC) return;
      isDragging = true; draggedSlug = i.slug;
      e.dataTransfer.setData('text/plain', i.slug);
      e.dataTransfer.effectAllowed = 'move';
      el.classList.add('dragging');
    },
    ondragend: () => {
      setTimeout(() => { isDragging = false; }, 150);
      el.classList.remove('dragging'); draggedSlug = null;
      document.querySelectorAll('.col').forEach(c => c.classList.remove('drag-over'));
    }
  }, h('div', {class: 't'}, i.title), h('div', {class: 'm'}, meta));
  el.style.borderLeftColor = color;
  return el;
}
function render() {
  const rows = visible();
  const qOpen = ISSUES.filter(hasOpenQuestions).length;
  if ($('qbadge')) {
    $('qbadge').textContent = String(qOpen);
    $('qbadge').style.display = qOpen > 0 ? 'inline-block' : 'none';
  }
  const cols = COLUMNS.map(c => {
    const mine = rows.filter(i => colOf(i) === c).sort((a, b) => (RANK[a.priority] ?? 1) - (RANK[b.priority] ?? 1) || a.slug.localeCompare(b.slug));
    const limit = expanded[c.id] ? mine.length : SHOWN;
    const box = h('div', {class: 'cards'}, mine.slice(0, limit).map(i => card(i, c.color)));
    if (mine.length > limit) box.append(h('div', {class: 'more'}, h('a', {onclick: () => { expanded[c.id] = true; render(); }}, `Show ${mine.length - limit} more`)));
    const col = h('section', {
      class: 'col',
      ondragover: (e) => { if (STATIC) return; e.preventDefault(); col.classList.add('drag-over'); },
      ondragleave: (e) => { if (!col.contains(e.relatedTarget)) col.classList.remove('drag-over'); },
      ondrop: (e) => {
        if (STATIC) return;
        e.preventDefault(); col.classList.remove('drag-over');
        const slug = e.dataTransfer.getData('text/plain') || draggedSlug;
        if (!slug || !BY[slug]) return;
        const item = BY[slug];
        if (colOf(item).id === c.id) return;
        const target = c.id === 'done' ? (item.type === 'bug' ? 'fixed' : 'done') : c.defaultStatus;
        moveToStatus(slug, target);
      }
    }, h('h2', {}, h('span', {}, c.title), h('span', {}, String(mine.length))), box);
    col.style.borderTopColor = c.color;
    return col;
  });
  const keep = [...document.querySelectorAll('.cards')].map(e => e.scrollTop);
  $('board').replaceChildren(...cols);
  document.querySelectorAll('.cards').forEach((e, n) => e.scrollTop = keep[n] || 0);
}
function link(slug) {
  const t = BY[slug];
  return t ? h('div', {}, h('a', {onclick: () => open(slug)}, t.title), ' ', h('code', {}, t.status)) : h('code', {}, slug);
}
const drafts = {};
function commentBox(slug) {
  const ta = h('textarea', {class: 'reply', rows: 4, placeholder: 'Answer or comment (Ctrl+Enter sends)'});
  ta.value = drafts[slug] || '';
  ta.oninput = () => { drafts[slug] = ta.value; };
  const btn = h('button', {}, 'Add comment');
  const send = async () => {
    if (!ta.value.trim()) return;
    btn.disabled = true;
    setStatusMsg(`Commenting on ${slug}...`);
    try {
      const res = await fetch('/api/issue/comment', {method:'POST', headers:{'Content-Type':'application/json'}, body:JSON.stringify({slug, text:ta.value})});
      const data = await res.json();
      if (!res.ok || data.error) throw new Error(data.error || 'Failed');
      delete drafts[slug];
      setStatusMsg(`Commented on ${slug}`);
      fetchIssues();
    } catch (err) { btn.disabled = false; setStatusMsg(`Error: ${err.message}`, true); }
  };
  btn.onclick = send;
  ta.onkeydown = e => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) send(); };
  return h('div', {class: 'reply-box'}, ta, btn);
}
function open(slug) {
  const i = BY[slug];
  if (!i) return;
  current = slug;
  history.replaceState(null, '', '#' + slug);
  const kids = ISSUES.filter(k => k.parent === slug || (k.epic === slug && !k.parent));
  const blocks = ISSUES.filter(k => k.blockedBy.includes(slug));
  const row = (k, v) => v && v.length !== 0 ? [h('dt', {}, k), h('dd', {}, v)] : [];
  const statusSelect = h('select', {
    class: 'status-dropdown', disabled: STATIC,
    onchange: (e) => { if (e.target.value && e.target.value !== i.status) moveToStatus(i.slug, e.target.value); }
  });
  for (const grp of getStatusOptions(i.type)) {
    const og = h('optgroup', {label: grp.group});
    for (const opt of grp.options) {
      const o = h('option', {value: opt.value}, opt.label);
      if (opt.value === i.status) o.selected = true;
      og.append(o);
    }
    statusSelect.append(og);
  }
  $('detail').replaceChildren(
    h('div', {class: 'detail-header'},
      h('code', {}, i.slug),
      h('div', {class: 'detail-actions'},
        h('button', {class: 'btn-delete', disabled: STATIC, onclick: () => deleteTicket(i.slug, i.title)}, 'Delete'),
        h('button', {onclick: () => { current = null; $('detail').style.display = 'none'; history.replaceState(null, '', '#'); }}, 'Close')
      )
    ),
    h('h2', {}, i.title),
    h('dl', {},
      h('dt', {}, 'Status'), h('dd', {}, statusSelect),
      row('Type', i.type), row('Priority', i.priority),
      row('Epic', i.epic ? link(i.epic) : ''), row('Parent', i.parent ? link(i.parent) : ''),
      row('Blocked by', i.blockedBy.map(link)), row('Blocks', blocks.map(k => link(k.slug))),
      row('Related', i.related.map(link)), row('Assignee', i.assignee), row('Labels', i.labels.join(', ')),
      row('Created', i.created), row('Updated', i.updated), row('Closed', i.closed)
    ),
    h('pre', {}, i.body.replace(/^# .*\n+/, '').trim()),
    ...(STATIC ? [] : [commentBox(i.slug)]),
    ...(kids.length ? [h('h3', {}, `Children (${kids.length})`), ...kids.map(k => link(k.slug))] : [])
  );
  $('detail').style.display = 'block';
  $('detail').scrollTop = 0;
}
function setStatusMsg(text, isError) {
  $('status').className = isError ? 'bad' : '';
  $('status').textContent = text;
}
function fetchIssues() {
  if (STATIC) return;
  fetch('/api/issues', {cache: 'no-store'}).then(r => r.json()).then(apply)
    .catch(() => setStatusMsg('board server not reachable', true));
}
async function moveToStatus(slug, newStatus) {
  const item = BY[slug];
  if (!item || item.status === newStatus || STATIC) return;
  const old = item.status;
  item.status = newStatus; render(); if (current === slug) open(slug);
  setStatusMsg(`Moving ${slug} to ${newStatus}...`);
  try {
    const res = await fetch('/api/issue/move', {method:'POST', headers:{'Content-Type':'application/json'}, body:JSON.stringify({slug, status:newStatus})});
    const data = await res.json();
    if (!res.ok || data.error) throw new Error(data.error || 'Failed');
    setStatusMsg(`Moved ${slug} to ${newStatus}`); fetchIssues();
  } catch (err) {
    item.status = old; render(); if (current === slug) open(slug);
    setStatusMsg(`Error: ${err.message}`, true);
  }
}
async function deleteTicket(slug, title) {
  if (STATIC || !window.confirm(`Delete "${title || slug}" (${slug}) permanently?`)) return;
  setStatusMsg(`Deleting ${slug}...`);
  try {
    const res = await fetch('/api/issue/delete', {method:'POST', headers:{'Content-Type':'application/json'}, body:JSON.stringify({slug})});
    const data = await res.json();
    if (!res.ok || data.error) throw new Error(data.error || 'Failed');
    current = null; $('detail').style.display = 'none'; history.replaceState(null, '', '#');
    ISSUES = ISSUES.filter(x => x.slug !== slug); delete BY[slug];
    render(); filters(); setStatusMsg(`Deleted ${slug}`); fetchIssues();
  } catch (err) { setStatusMsg(`Error: ${err.message}`, true); }
}
let lastStamp = null;
function apply(d) {
  if (d.error) { setStatusMsg(d.error, true); return; }
  setStatusMsg(`${d.issues.length} issues · ${d.generated}` + (STATIC ? ' · snapshot' : ' · live'));
  if (d.stamp === lastStamp) return;
  lastStamp = d.stamp;
  ISSUES = d.issues; BY = Object.fromEntries(ISSUES.map(i => [i.slug, i]));
  filters(); render();
  if (current && BY[current]) open(current);
}
renderSubbar();
apply(JSON.parse($('seed').textContent));
['epic', 'type', 'label', 'hideWrap'].forEach(id => $(id).onchange = () => { expanded = {}; render(); });
$('q').oninput = () => { expanded = {}; render(); };
if (location.hash.length > 1 && BY[decodeURIComponent(location.hash.slice(1))]) open(decodeURIComponent(location.hash.slice(1)));
if (!STATIC) setInterval(fetchIssues, 2000);
</script></body></html>
"""


PAGE_QUESTIONS = r"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>SYRUP Questions</title>
<style>
:root{--bg:#0c0f14;--panel:#131822;--card:#181f2c;--ink:#e7edf7;--muted:#8c98ad;--line:#252f40;--accent:#38bdf8;--q:#f472b6;--done:#34d399;--block:#f87171}
@media (prefers-color-scheme:light){:root{--bg:#f2f5f9;--panel:#ffffff;--card:#ffffff;--ink:#141b26;--muted:#5b677d;--line:#d4dce8;--accent:#0284c7;--q:#db2777;--done:#059669;--block:#dc2626}}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--ink);font:14px/1.45 system-ui,-apple-system,"Segoe UI",sans-serif;height:100vh;display:flex;flex-direction:column}
header{display:flex;flex-wrap:wrap;gap:10px;align-items:center;padding:10px 16px;background:var(--panel);border-bottom:1px solid var(--line)}
header h1{font-size:15px;margin:0 6px 0 0}
a{color:var(--accent);text-decoration:none}
.back{padding:4px 12px;border:1px solid var(--line);border-radius:99px;font-size:12.5px;font-weight:600}
.back:hover{background:var(--accent);color:#09101a;border-color:var(--accent)}
button{font:inherit;padding:6px 12px;border:1px solid var(--line);border-radius:7px;background:var(--bg);color:var(--ink);cursor:pointer}
button:disabled{opacity:.4;cursor:not-allowed}
#pos{margin-left:auto;font-size:12px;color:var(--muted)}#msg{font-size:12px;color:var(--muted)}#msg.bad{color:var(--block)}
#wrap{flex:1;display:flex;min-height:0}#main{flex:1;display:flex;padding:12px;min-width:0;min-height:0}
#aside{width:240px;border-left:1px solid var(--line);background:var(--panel);overflow-y:auto;padding:12px 10px;flex:none}
#aside h3{font-size:11.5px;text-transform:uppercase;letter-spacing:.05em;color:var(--muted);margin:0 0 8px}
.hist{display:block;padding:6px 8px;border-radius:7px;border:1px solid var(--line);margin:5px 0;font-size:12.5px;cursor:pointer;background:var(--bg)}
.hist:hover,.hist.cur{border-color:var(--accent)}.hist .ck{color:var(--done);font-weight:700}
.card{flex:1;display:flex;flex-direction:column;background:var(--card);border:1px solid var(--line);border-radius:12px;min-height:0;overflow:hidden}
.top{padding:12px 16px 10px;border-bottom:1px solid var(--line)}.top .slug{font:12px ui-monospace,Menlo,Consolas,monospace;color:var(--muted)}.top h2{font-size:18px;margin:4px 0 8px}
.badges{display:flex;flex-wrap:wrap;gap:6px;font-size:11.5px}
.chip{padding:1px 8px;border-radius:99px;border:1px solid var(--line);color:var(--muted)}
.chip.q{color:#fff;background:var(--q);border-color:var(--q)}.chip.ok{color:var(--done);border-color:var(--done)}
.cols{flex:1;display:flex;min-height:0}
.left{flex:1;padding:14px 16px;overflow-y:auto;border-right:1px solid var(--line);min-width:0}
.right{flex:1.25;padding:14px 16px;overflow-y:auto;min-width:0;display:flex;flex-direction:column;gap:10px}
.colhead{font-size:11px;text-transform:uppercase;letter-spacing:.05em;color:var(--muted);margin:0 0 6px}
.desc{white-space:pre-wrap;overflow-wrap:anywhere}
.answers{margin-top:14px;background:#3a3410;border:1px solid #6b5d12;color:#f6e9a8;border-radius:8px;padding:10px 12px;white-space:pre-wrap}
@media (prefers-color-scheme:light){.answers{background:#fef9c3;border-color:#fde047;color:#713f12}}
.answers .lbl{display:block;font-weight:700;margin-bottom:4px;font-size:11.5px;text-transform:uppercase}
.qcard{background:var(--bg);border:1px solid var(--line);border-left:3px solid var(--q);border-radius:8px;padding:10px 12px}
.qcard.answered{border-left-color:var(--done)}.qcard .qt{white-space:pre-wrap;font-weight:600}
.qcard .ans{white-space:pre-wrap;margin-top:7px;padding-top:7px;border-top:1px dashed var(--line);color:var(--muted)}.qcard .ans b{color:var(--done)}
.rawbox{flex:1;width:100%;resize:none;background:var(--bg);color:var(--ink);border:1px solid var(--line);border-radius:8px;padding:10px 12px;font:12.5px/1.5 ui-monospace,Menlo,Consolas,monospace}
.bottom{border-top:1px solid var(--line);padding:10px 12px;display:flex;gap:8px;align-items:flex-end;flex-wrap:wrap}
.reply{flex:1;min-width:220px;resize:vertical;background:var(--bg);color:var(--ink);border:1px solid var(--line);border-radius:8px;padding:9px 11px;font:13px/1.45 system-ui,-apple-system,"Segoe UI",sans-serif}
.send{background:var(--accent);color:#09101a;border-color:var(--accent);font-weight:700}
.empty{color:var(--muted);text-align:center;margin-top:60px}
@media (max-width:760px){.cols{flex-direction:column}.left{border-right:none;border-bottom:1px solid var(--line)}#aside{display:none}}
</style></head><body>
<header><h1>SYRUP Questions</h1><a class="back" href="/">&larr; Board</a><span id="msg"></span><span id="pos"></span></header>
<div id="wrap"><div id="main"></div><aside id="aside"><h3>Answered (open)</h3><div id="hist"></div></aside></div>
<script id="seed" type="application/json">__SEED__</script>
<script>
const CLOSED = ['done','fixed','wontfix','duplicate','cannot-reproduce','obsolete'];
const HKEY = 'syrup-q-history';
const ME = "__ME__";
const $ = id => document.getElementById(id);
function h(tag, attrs, ...kids){
  const e = document.createElement(tag);
  for(const [k,v] of Object.entries(attrs||{})){
    if(k==='class') e.className=v; else if(k.startsWith('on')) e[k]=v;
    else if(typeof v==='boolean'){ if(v) e.setAttribute(k,''); } else if(v!=null&&v!==false) e.setAttribute(k,v);
  }
  for(const k of kids.flat()) if(k!=null) e.append(k.nodeType?k:document.createTextNode(k));
  return e;
}
let ALL=[], BY={}, DECK=[], idx=0, lastStamp=null, view=null, renderedSlug=null, renderedSig=null;
const drafts = {};
const hasQ = i => i.body && i.body.includes('❓');
const isClosed = i => CLOSED.includes(i.status);
function pending(body){
  body = body||''; let at=-1, m; const re = new RegExp('(^|\\n)###[^\\n]*@'+ME+'[^\\n]*','g');
  while((m=re.exec(body))) at = m.index + m[0].length;
  return at<0 ? body : body.slice(at);
}
const qCount = body => (body||'').split('❓').length - 1;
function unanswered(i){
  const parts = pending(i.body).split('❓'); let n=0;
  for(let k=1;k<parts.length;k++) if(!parts[k].includes('➡')) n++;
  return n;
}
function parse(body){
  body = (body||'').replace(/^# .*\n+/,'');
  let desc = '';
  const m = body.match(/##\s*Description\s*\n([\s\S]*?)(?=\n##\s|\n####\s|❓|$)/i);
  desc = m ? m[1].trim() : body.split('❓')[0].replace(/^#{1,6}\s.*$/gm,'').trim();
  const qs = pending(body).split('❓').slice(1).map(seg=>{
    const parts = seg.split('➡');
    const q = parts[0].replace(/\n?-{3,}\s*$/,'').replace(/\*\*/g,'').trim();
    const ans = parts[1] ? parts[1].split(/\n-{3,}|\n####|\n###\s/)[0].replace(/️/g,'').replace(/\*\*/g,'').trim() : '';
    return {q, ans};
  }).filter(x=>x.q);
  return {desc, qs};
}
function loadHist(){ try{ return JSON.parse(localStorage.getItem(HKEY))||[]; }catch{ return []; } }
function saveHist(a){ try{ localStorage.setItem(HKEY, JSON.stringify(a.slice(0,200))); }catch{} }
function markAnswered(slug, answer){ const a = loadHist().filter(x=>x.slug!==slug); a.unshift({slug, ts:Date.now(), answer:answer||'', q:qCount((BY[slug]||{}).body)}); saveHist(a); }
const answeredByMe = slug => loadHist().some(x=>x.slug===slug && (x.q||0) >= qCount((BY[slug]||{}).body));
function myComment(body){
  const re = new RegExp('###[^\\n]*@'+ME+'[^\\n]*\\n+([\\s\\S]*?)(?=\\n### |$)','g');
  let m, last=null; while((m=re.exec(body||''))) last=m[1];
  return last ? last.trim() : '';
}
const isAnswered = i => { const p = pending(i.body); return answeredByMe(i.slug) || !p.includes('❓') || /(?:^|\n)(?:Answered\b|##\s*Decided\b)/.test(p); };
function answerFor(slug){
  const e = loadHist().find(x=>x.slug===slug);
  if(e && e.answer) return e.answer;
  const b = (BY[slug]||{}).body||'';
  const mine = myComment(b);
  if(mine) return mine;
  const m = b.match(/(?:^|\n)((?:Answered\b|##\s*Decided\b)[\s\S]*?)(?:\n#{1,6}\s|$)/);
  return m ? m[1].trim() : '';
}
function activeIssue(){ return (view && BY[view]) ? BY[view] : DECK[idx]; }
function issueSig(i){ return i ? JSON.stringify([i.slug,i.title,i.type,i.status,i.body,Boolean(view),answerFor(i.slug)]) : ''; }
function build(payload){
  ALL = payload.issues||[]; BY = Object.fromEntries(ALL.map(i=>[i.slug,i]));
  const curSlug = DECK[idx] && DECK[idx].slug;
  DECK = ALL.filter(i=>hasQ(i)&&!isClosed(i)&&!isAnswered(i)).sort((a,b)=>unanswered(b)-unanswered(a)||a.slug.localeCompare(b.slug));
  const found = DECK.findIndex(i=>i.slug===curSlug);
  idx = found>=0 ? found : Math.min(idx, Math.max(0, DECK.length-1));
  const next = activeIssue();
  if(next && next.slug===renderedSlug && issueSig(next)===renderedSig){ renderHist(); return; }
  render();
}
function go(n){ view=null; if(!DECK.length){ render(); return; } idx=Math.max(0,Math.min(DECK.length-1,n)); render(); }
function jump(slug){ const n=DECK.findIndex(i=>i.slug===slug); if(n>=0) go(n); else if(BY[slug]){ view=slug; render(); } }
function setMsg(t,bad){ $('msg').className=bad?'bad':''; $('msg').textContent=t; }
function render(){
  renderHist();
  const i = activeIssue();
  if(!i){ $('pos').textContent=''; $('main').replaceChildren(h('div',{class:'empty'},'No open tickets with unanswered questions.')); return; }
  $('pos').textContent = view ? '✓ answered' : `${idx+1} / ${DECK.length}`;
  const {desc, qs} = parse(i.body);
  const totalQ = qs.length, un = unanswered(i), answered = isAnswered(i), myAnswer = answerFor(i.slug);
  const badges = [h('span',{class:'chip'},i.type), h('span',{class:'chip '+(un?'q':'ok')}, un?`${un} unanswered`:'all proposed')];
  if(answered) badges.push(h('span',{class:'chip ok'},'✓ answered'));
  const right = totalQ
    ? h('div',{class:'right'}, h('div',{class:'colhead'},'Questions'),
        ...qs.map(x=>h('div',{class:'qcard'+(x.ans?' answered':'')}, h('div',{class:'qt'},x.q), x.ans?h('div',{class:'ans'},h('b',{},'Proposed: '),x.ans):null)))
    : h('div',{class:'right'}, h('div',{class:'colhead'},'Raw ticket'), h('textarea',{class:'rawbox',readonly:true},(i.body||'').replace(/^# .*\n+/,'').trim()));
  const ta = h('textarea',{class:'reply',rows:3,placeholder:'Your answer / decision (Ctrl+Enter sends & advances)'});
  const tmpl = totalQ ? qs.map((_,n)=>`Q${n+1}: `).join('\n\n') : '';
  if(drafts[i.slug]===undefined) drafts[i.slug] = (answered && myAnswer) || tmpl;
  ta.value = drafts[i.slug]; ta.oninput = ()=>{ drafts[i.slug]=ta.value; };
  const send = h('button',{class:'send'},'Comment & next →');
  const doSend = async ()=>{
    if(!ta.value.trim()) return;
    send.disabled=true; setMsg(`Commenting on ${i.slug}...`);
    try{
      const r = await fetch('/api/issue/comment',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({slug:i.slug,text:ta.value})});
      const d = await r.json();
      if(!r.ok||d.error) throw new Error(d.error||'Failed');
      const saved = ta.value; delete drafts[i.slug]; markAnswered(i.slug, saved);
      setMsg(`Commented on ${i.slug}`); await refresh(true); go(idx);
    }catch(err){ send.disabled=false; setMsg('Error: '+err.message, true); }
  };
  send.onclick = doSend;
  ta.onkeydown = e => { if(e.key==='Enter'&&(e.ctrlKey||e.metaKey)){ e.preventDefault(); doSend(); } };
  renderedSlug = i.slug; renderedSig = issueSig(i);
  $('main').replaceChildren(h('div',{class:'card'},
    h('div',{class:'top'}, h('div',{class:'slug'},i.slug), h('h2',{},i.title), h('div',{class:'badges'},badges)),
    h('div',{class:'cols'},
      h('div',{class:'left'}, h('div',{class:'colhead'},'Description'), h('div',{class:'desc'},desc||'(no description)'),
        myAnswer?h('div',{class:'answers'},h('span',{class:'lbl'},'Answers'),myAnswer):null),
      right),
    h('div',{class:'bottom'},
      h('button',{onclick:()=>go(idx-1), disabled:!view&&idx<=0},'←'),
      h('button',{onclick:()=>go(idx+1), disabled:!view&&idx>=DECK.length-1},'→'),
      ta, send)));
}
function renderHist(){
  const cur = view || (DECK[idx] && DECK[idx].slug);
  const rows = ALL.filter(i=>hasQ(i)&&!isClosed(i)&&isAnswered(i))
    .sort((a,b)=>(answeredByMe(a.slug)?0:1)-(answeredByMe(b.slug)?0:1)||a.title.localeCompare(b.title));
  $('hist').replaceChildren(...(rows.length ? rows.map(i=>h('div',{class:'hist'+(i.slug===cur?' cur':''), onclick:()=>jump(i.slug)}, h('span',{class:'ck'},'✓ '), i.title)) : [h('div',{class:'empty',style:'margin-top:8px'},'nothing yet')]));
}
async function refresh(force){
  try{ const r=await fetch('/api/issues',{cache:'no-store'}); const d=await r.json();
    if(d.error||(!force&&d.stamp===lastStamp)) return;
    lastStamp=d.stamp; build(d);
  }catch{}
}
document.addEventListener('keydown', e=>{
  if(e.target.tagName==='TEXTAREA'||e.target.tagName==='INPUT') return;
  if(e.key==='ArrowLeft') go(idx-1); else if(e.key==='ArrowRight') go(idx+1);
});
const seed = JSON.parse($('seed').textContent); lastStamp = seed.stamp; build(seed);
setInterval(()=>refresh(false), 4000);
</script></body></html>
"""


class Cache:
    def __init__(self) -> None:
        self.lock = threading.Lock()
        self.stamp: tuple[int, float] | None = None
        self.payload: dict = {"error": "Reading issues...", "issues": [], "generated": "", "stamp": ""}

    def invalidate(self) -> None:
        with self.lock:
            self.stamp = None

    def refresh(self) -> dict:
        sig = signature()
        with self.lock:
            if sig == self.stamp and not self.payload.get("error"):
                return self.payload
            try:
                self.payload = {
                    "issues": load_issues(),
                    "generated": time.strftime("%a %H:%M:%S"),
                    "stamp": f"{sig[0]}:{sig[1]}",
                }
                self.stamp = sig
            except IssuectlError as exc:
                self.payload = {"error": str(exc), "issues": [], "generated": "", "stamp": "error"}
            return self.payload


def render_board(payload: dict) -> str:
    seed = json.dumps(payload).replace("</", "<\\/")
    return PAGE_BOARD.replace("__SEED__", seed).replace("__ME__", owner_slug())


def render_questions(payload: dict) -> str:
    seed = json.dumps(payload).replace("</", "<\\/")
    return PAGE_QUESTIONS.replace("__SEED__", seed).replace("__ME__", owner_slug())


def lan_ip() -> str:
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        try:
            s.connect(("10.255.255.255", 1))
            return s.getsockname()[0]
        except OSError:
            return "127.0.0.1"


def serve(host: str, port: int) -> int:
    cache = Cache()
    first = cache.refresh()
    if first.get("error"):
        print(first["error"], file=sys.stderr)
        return 1

    class Handler(http.server.BaseHTTPRequestHandler):
        def _send(self, code: int, ctype: str, body: bytes) -> None:
            try:
                self.send_response(code)
                self.send_header("Content-Type", ctype)
                self.send_header("Content-Length", str(len(body)))
                self.send_header("Cache-Control", "no-store")
                self.end_headers()
                self.wfile.write(body)
            except ConnectionError:
                pass

        def do_GET(self) -> None:  # noqa: N802
            path = self.path.split("?")[0]
            if path == "/api/issues":
                self._send(200, "application/json", json.dumps(cache.refresh()).encode())
            elif path == "/":
                self._send(200, "text/html; charset=utf-8", render_board(cache.refresh()).encode())
            elif path == "/questions":
                self._send(200, "text/html; charset=utf-8", render_questions(cache.refresh()).encode())
            else:
                self._send(204, "text/plain", b"")

        def do_POST(self) -> None:  # noqa: N802
            path = self.path.split("?")[0]
            length = int(self.headers.get("Content-Length", 0))
            raw = self.rfile.read(length) if length > 0 else b""
            try:
                body = json.loads(raw.decode("utf-8")) if raw else {}
            except Exception as exc:
                self._send(400, "application/json", json.dumps({"error": f"Invalid JSON: {exc}"}).encode())
                return

            try:
                if path == "/api/issue/move":
                    slug, status = body.get("slug"), body.get("status")
                    if not slug or not status:
                        raise IssuectlError("Missing slug or status")
                    move_issue(slug, status)
                    cache.invalidate()
                    self._send(200, "application/json", json.dumps({"ok": True, "slug": slug, "status": status}).encode())
                elif path == "/api/issue/comment":
                    slug = body.get("slug") or ""
                    add_comment(slug, str(body.get("text") or ""))
                    cache.invalidate()
                    self._send(200, "application/json", json.dumps({"ok": True, "slug": slug}).encode())
                elif path == "/api/issue/delete":
                    slug = body.get("slug") or ""
                    delete_issue(slug)
                    cache.invalidate()
                    self._send(200, "application/json", json.dumps({"ok": True, "slug": slug}).encode())
                else:
                    self._send(404, "application/json", json.dumps({"error": "Not found"}).encode())
            except IssuectlError as exc:
                self._send(400, "application/json", json.dumps({"error": str(exc)}).encode())
            except Exception as exc:
                self._send(500, "application/json", json.dumps({"error": f"Server error: {exc}"}).encode())

        def log_message(self, *args) -> None:
            pass

    try:
        server = http.server.ThreadingHTTPServer((host, port), Handler)
    except OSError:
        print(f"Port {port} is busy: pick another with BOARD_PORT=<n>.", file=sys.stderr)
        return 1

    server.daemon_threads = True
    local = host in ("0.0.0.0", "::")
    url = f"http://127.0.0.1:{port}" if local else f"http://{host}:{port}"
    print(f"{REPO_NAME} studio board live at {url} ({len(first['issues'])} issues; Ctrl+C stops).", flush=True)
    if local or host not in ("127.0.0.1", "localhost", "::1"):
        print(f"LAN: http://{lan_ip() if local else host}:{port}", flush=True)
    if not os.environ.get("NO_BROWSER"):
        webbrowser.open(url)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="SYRUP studio Kanban board and /questions deck.")
    ap.add_argument("command", nargs="?", default="serve", choices=("serve", "html"))
    ap.add_argument("--host", default=os.environ.get("BOARD_HOST", "127.0.0.1"))
    ap.add_argument("--port", type=int, default=DEFAULT_PORT)
    args = ap.parse_args()

    if args.command == "serve":
        return serve(args.host, args.port)

    payload = Cache().refresh()
    if payload.get("error"):
        print(payload["error"], file=sys.stderr)
        return 1
    out = Path(tempfile.gettempdir()) / "syrup-board.html"
    out.write_text(render_board(payload), encoding="utf-8")
    print(f"Wrote {out}")
    if not os.environ.get("NO_BROWSER"):
        webbrowser.open(out.as_uri())
    return 0


if __name__ == "__main__":
    sys.exit(main())
