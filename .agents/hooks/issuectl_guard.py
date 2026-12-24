#!/usr/bin/env python3
from __future__ import annotations

import json
import os
import re
import sys

ISSUE_ITEM_RE = re.compile(r"(?:^|/)issues/(?:.+/)?[^/]+/item\.md$", re.IGNORECASE)
FRONTMATTER_KEY_RE = re.compile(
    r"(?m)^(id|slug|title|status|type|priority|epic|parent|blocked_by|blocks|related|labels|"
    r"created|updated|closed|closed_by|assignee|owner|reporter|reviewer|review_status|size|"
    r"lane|collision|preparation|scheduling|provenance|disposition_reason|duplicate_of):"
)

FRONTMATTER_MSG = (
    "Blocked: do not hand-edit YAML frontmatter in issues/*/item.md. "
    "Use `issuectl update`, `issuectl set`, `issuectl close`, or `issuectl depend` "
    "(see AGENTS.md). Editing the markdown body below the closing `---` is allowed."
)


def norm_path(path: str) -> str:
    return path.replace("\\", "/")


def extract_frontmatter(file_path: str) -> str:
    if not file_path or not os.path.isfile(file_path):
        return ""
    try:
        with open(file_path, "r", encoding="utf-8", errors="replace") as fh:
            text = fh.read()
    except OSError:
        return ""
    if not text.startswith("---"):
        return ""
    end = text.find("\n---", 3)
    if end == -1:
        return text
    return text[: end + 4]


def touches_frontmatter(file_path: str, tool_name: str, args: dict) -> bool:
    if tool_name in ("write_file", "Write", "write_to_file"):
        if args.get("Append") is True:
            return False
        return os.path.isfile(file_path)

    frontmatter = extract_frontmatter(file_path)
    targets: list[str] = []
    for key in ("Target", "old_string", "TargetContent"):
        val = args.get(key)
        if isinstance(val, str) and val:
            targets.append(val)
    for list_key, item_keys in (
        ("Edits", ("Target",)),
        ("edits", ("old_string",)),
        ("ReplacementChunks", ("TargetContent",)),
    ):
        items = args.get(list_key)
        if isinstance(items, list):
            for item in items:
                if isinstance(item, dict):
                    for k in item_keys:
                        val = item.get(k)
                        if isinstance(val, str) and val:
                            targets.append(val)

    for snippet in targets:
        if frontmatter and snippet in frontmatter:
            return True
        if "---" in snippet and FRONTMATTER_KEY_RE.search(snippet):
            return True
        if FRONTMATTER_KEY_RE.search(snippet) and (
            not frontmatter or snippet.splitlines()[0] in frontmatter
        ):
            return True
    return False


def main() -> int:
    try:
        payload = json.load(sys.stdin)
    except Exception:
        print("{}")
        return 0

    is_agy = "toolCall" in payload or "hookEventName" in payload
    if is_agy:
        event = payload.get("hookEventName", "")
        tool_call = payload.get("toolCall") or {}
        tool_name = tool_call.get("name", "")
        args = tool_call.get("args") or {}
        file_path = args.get("Path") or args.get("TargetFile") or ""
    else:
        event = payload.get("hook_event_name", "")
        tool_name = payload.get("tool_name", "")
        args = payload.get("tool_input") or {}
        file_path = args.get("file_path") or ""

    normalized = norm_path(file_path)

    if event == "PreToolUse" and ISSUE_ITEM_RE.search(normalized):
        if touches_frontmatter(file_path, tool_name, args):
            if is_agy:
                print(json.dumps({"decision": "deny", "reason": FRONTMATTER_MSG}))
            else:
                print(
                    json.dumps(
                        {
                            "hookSpecificOutput": {
                                "hookEventName": "PreToolUse",
                                "permissionDecision": "deny",
                                "permissionDecisionReason": FRONTMATTER_MSG,
                            }
                        }
                    )
                )
            return 0

    if is_agy and event == "PreToolUse":
        print(json.dumps({"decision": "allow"}))
    else:
        print("{}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
