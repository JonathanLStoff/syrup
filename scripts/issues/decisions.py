#!/usr/bin/env python3
"""Keep DECISIONS.md in step with the tickets, and carry the owner's new answers back into them."""
from __future__ import annotations

import datetime
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LIST = ROOT / "DECISIONS.md"
ADR = ROOT / "docs" / "adr" / "0007-owner-changed-answers.md"
LIBS = ROOT.parent / "rust_libs"
REPOS = {"syrup": ROOT, "atome": LIBS / "atome", "vtome": LIBS / "vtome"}
CLOSED = {"done", "fixed", "wontfix", "duplicate", "cannot-reproduce", "obsolete"}

QUESTION = re.compile(r"❓ \*\*Q(\d+)\*\* - \*\*(.+?)\*\*:(.*?)➡️(.*?)(?=\n---|\n❓|\n## |\Z)", re.S)
SLOT = re.compile(r"<!-- ([\w-]+/[\w-]+) Q(\d+) -->\n(.*?)<!-- end -->", re.S)
MARK = "**New answer:**"

INTRO = """# Decisions

Every choice made for you while building SYRUP, atome and vtome.

**To change one:** type after `New answer:` and save. The agent applies it, updates the ticket and saves it as an ADR.
Leave it empty to keep the current answer. Everything else in this file is rebuilt, so only write after `New answer:`.
"""


def flat(text: str) -> str:
    return re.sub(r"\s+", " ", text).strip()


def issuectl(repo: str, *args: str) -> None:
    subprocess.run(["issuectl", "--root", str(REPOS[repo]), *args], check=True, stdout=subprocess.DEVNULL)


def write(path: Path, text: str) -> None:
    temporary = path.with_name(path.name + ".tmp")
    temporary.write_text(text, encoding="utf-8", newline="\n")
    os.replace(temporary, path)


def status_of(text: str) -> str:
    return re.search(r"^status: (\S+)", text, re.M).group(1)


def section(text: str, name: str) -> tuple[int, int] | None:
    start = re.search(rf"^## {name}\n", text, re.M)
    if not start:
        return None
    end = re.compile(r"^## ", re.M).search(text, start.end())
    return start.end(), end.start() if end else len(text)


def decided(text: str, number: str) -> str | None:
    span = section(text, "Decided")
    lines = re.findall(rf"^- [\d-]+, Q{number}: (.*)$", text[slice(*span)], re.M) if span else []
    return lines[-1] if lines else None


def ticket(key: str) -> Path:
    repo, slug = key.split("/")
    return REPOS[repo] / "issues" / slug / "item.md"


def apply(key: str, number: str, answer: str) -> None:
    repo, slug = key.split("/")
    path = ticket(key)
    text = path.read_text(encoding="utf-8")
    question = next((q for q in QUESTION.findall(text) if q[0] == number), None)
    if question is None:
        raise SystemExit(f"{key} no longer has Q{number}, so this answer was left in {LIST.name}: {answer}")
    today = datetime.date.today().isoformat()
    entry = f'the owner answered "{answer}"'
    if decided(text, number) != entry:
        line = f"- {today}, Q{number}: {entry}\n"
        span = section(text, "Decided")
        if span:
            text = text[: span[1]].rstrip("\n") + "\n" + line + ("\n" + text[span[1] :] if text[span[1] :] else "")
        else:
            end = section(text, "Design questions")[1]
            text = text[:end].rstrip("\n") + f"\n\n## Decided\n\n{line}" + ("\n" + text[end:] if text[end:] else "")
        write(path, text)
    record = ADR.read_text(encoding="utf-8")
    cells = [today, f"`{key}` Q{number}", flat(question[1]), answer]
    row = "| " + " | ".join(cell.replace("|", "\\|") for cell in cells) + " |\n"
    if row not in record:
        write(ADR, record.rstrip("\n") + "\n" + row)
    if status_of(text) in CLOSED:
        issuectl(repo, "update", slug, "--status", "open")
    print(f"REWORK {key} Q{number} ({flat(question[1])}): {answer}")


def answers(text: str) -> dict[tuple[str, str], str]:
    found = {}
    for key, number, body in SLOT.findall(text):
        found[key, number] = flat(body.split(MARK, 1)[1]) if MARK in body else flat(body)
    return found


def render() -> str:
    waiting, chosen = [], []
    for repo, root in REPOS.items():
        for path in sorted((root / "issues").glob("*/item.md")):
            text = path.read_text(encoding="utf-8")
            questions = QUESTION.findall(text)
            if not questions:
                continue
            key = f"{repo}/{path.parent.name}"
            title = re.search(r"^# (.*)$", text, re.M).group(1)
            tldr = re.search(r"^\*\*TLDR:\*\* (.*)$", text, re.M)
            head = f"## {title}\n\n{tldr.group(1) + ' ' if tldr else ''}*({key}, {status_of(text)})*\n"
            parts: dict[bool, list[str]] = {True: [], False: []}
            for number, name, body, recommendation in questions:
                answer = decided(text, number)
                lines = [f"- **{flat(name)}:** {flat(body)}", f"  - Rec: {flat(recommendation)}"]
                if answer and not answer.startswith("yes, the recommended answer"):
                    lines.append(f"  - Current answer: {answer}")
                slot = f"<!-- {key} Q{number} -->\n  - {MARK} \n<!-- end -->"
                parts[answer is None].append("\n".join(lines) + "\n" + slot + "\n")
            if parts[True]:
                waiting.append(head + "\n" + "\n".join(parts[True]))
            if parts[False]:
                chosen.append(head + "\n" + "\n".join(parts[False]))
    text = INTRO
    if waiting:
        text += "\n# Waiting for you\n\n" + "\n".join(waiting)
    return text + "\n# Already chosen\n\n" + "\n".join(chosen)


def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8")
    old = LIST.read_text(encoding="utf-8") if LIST.exists() else ""
    slots = answers(old)
    missing = {key.split("/")[0] for key, _ in slots if not ticket(key).parents[1].is_dir()}
    if missing:
        raise SystemExit(f"{LIST.name} covers {', '.join(sorted(missing))}, whose tickets are not on this computer")
    filled = {slot: answer for slot, answer in slots.items() if answer}
    if old.count(MARK) != len(slots) and old:
        raise SystemExit(f"a hidden marker in {LIST.name} was damaged; restore it so that no answer is lost")
    for (key, number), answer in filled.items():
        apply(key, number, answer)
    new = render()
    if LIST.exists() and LIST.read_text(encoding="utf-8") != old:
        raise SystemExit(f"{LIST.name} changed while this ran; run it again")
    if new != old:
        write(LIST, new)
    print(f"{LIST.name}: {len(answers(new))} choices, {len(filled)} new answers applied")


if __name__ == "__main__":
    main()
