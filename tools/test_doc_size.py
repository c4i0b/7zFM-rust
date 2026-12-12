#!/usr/bin/env python3
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TASK_INDEX = "docs/tasks.md"
TASK_DIR = "docs/tasks"
LINK = re.compile(r"\]\(([^)]+)\)")

BUDGETS = {
    "AGENTS.md": 60,
    "docs/README.md": 30,
    "docs/development.md": 130,
    "docs/architecture.md": 120,
    "docs/roadmap.md": 140,
    TASK_INDEX: 115,
    "docs/testing.md": 60,
    "docs/stack.md": 80,
    "docs/modeling.md": 80,
    "docs/features.md": 200,
    "docs/parity.md": 130,
    "docs/gaps.md": 180,
    "docs/ATTRIBUTION.md": 20,
    "docs/decisions.md": 115,
}
GENERATED = frozenset({"docs/parity-checklist.md"})
SOURCE_ROOTS = ("crates/sevenz-fm/src", "crates/sevenz-fm-core/src")
SOURCE_BUDGET = 1800


def check_sources(root, budget):
    errors = []
    for directory in SOURCE_ROOTS:
        for path in sorted((root / directory).rglob("*.rs")):
            count = len(path.read_text().splitlines())
            if count > budget:
                relative = path.relative_to(root).as_posix()
                errors.append(f"{relative}: {count} lines exceeds source budget {budget}")
    return errors


def maintained_docs(root):
    generated_names = {Path(name).name for name in GENERATED}
    return sorted(path for path in (root / "docs").glob("*.md")
                  if path.name not in generated_names)


def check(root, budgets):
    errors = []
    index_text = (root / "docs" / "README.md").read_text()
    for path in maintained_docs(root):
        relative = path.relative_to(root).as_posix()
        budget = budgets.get(relative)
        if budget is None:
            errors.append(f"{relative}: no declared budget")
            continue
        count = len(path.read_text().splitlines())
        if count > budget:
            errors.append(f"{relative}: {count} lines exceeds budget {budget}")
        if path.name != "README.md" and path.name not in index_text:
            errors.append(f"{relative}: missing from docs/README.md index")
    index_links = LINK.findall((root / TASK_INDEX).read_text())
    task_links = [link for link in index_links if link.startswith("tasks/")]
    linked_names = {Path(link).name for link in task_links}
    for path in sorted((root / TASK_DIR).glob("*.md")):
        if path.name not in linked_names:
            errors.append(f"{TASK_DIR}/{path.name}: not linked from {TASK_INDEX}")
    for link in task_links:
        if not (root / "docs" / link).is_file():
            errors.append(f"{TASK_INDEX}: broken task link {link}")
    return errors


def main():
    errors = check(ROOT, BUDGETS)
    for error in errors:
        print(f"doc-size guard: {error}", file=sys.stderr)
    if errors:
        print(f"doc-size guard: {len(errors)} failure(s)", file=sys.stderr)
        return 1
    print("doc-size guard: all maintained docs within budget and indexed")
    source_errors = check_sources(ROOT, SOURCE_BUDGET)
    for error in source_errors:
        print(f"source-size guard: {error}", file=sys.stderr)
    if source_errors:
        print(f"source-size guard: {len(source_errors)} failure(s)", file=sys.stderr)
        return 1
    print(f"source-size guard: all source files within {SOURCE_BUDGET} lines")
    return 0


if __name__ == "__main__":
    sys.exit(main())
