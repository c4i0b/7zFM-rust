#!/usr/bin/env python3
import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CATALOG = ROOT / "parity" / "catalog.toml"
REPO = "https://github.com/ip7z/7zip.git"
MARKER = "upstream-freshness-investigation"
BOT = "github-actions[bot]"
QUALIFIERS = {"UP_TO_DATE", "UPSTREAM_CHANGED", "UPSTREAM_UNAVAILABLE"}


def run(cmd, timeout=20):
    return subprocess.run(cmd, text=True, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, timeout=timeout, check=False)


def load_catalog(path=CATALOG):
    sys.path.insert(0, str(Path(__file__).parent))
    import parity
    return parity.parse_catalog(path.read_text())


def version_key(tag):
    return tuple(int(part) if part.isdigit() else 0
                 for part in re.findall(r"\d+", tag))


def fetch(cmd, runner, attempts=2):
    errors = []
    for _ in range(attempts):
        result = runner(cmd)
        if result.returncode == 0:
            return result.stdout.strip(), None
        errors.append(result.stdout.strip())
    return None, "; ".join(errors)


def read_version(root):
    text = (root / "Containerfile").read_text()
    match = re.search(r"^ARG SEVENZ_VERSION=(\S+)", text, re.MULTILINE)
    return match.group(1) if match else ""


def compare(catalog, root, runner, attempts=2):
    pinned = catalog["meta"]
    tag = pinned.get("upstream_tag", "")
    pinned_line, err = fetch(["git", "ls-remote", REPO, f"refs/tags/{tag}"],
                             runner, attempts)
    tags_text, tags_err = fetch(["git", "ls-remote", "--tags", REPO],
                                runner, attempts)
    if pinned_line is None and tags_text is None:
        return "UPSTREAM_UNAVAILABLE", (
            f"both upstream reads failed after {attempts} attempts: {err}; {tags_err}")
    commit = pinned_line.split()[0] if pinned_line else ""
    newer = []
    if tags_text:
        for line in tags_text.splitlines():
            match = re.search(r"refs/tags/([^\s]+)$", line)
            if match and match.group(1).startswith("26."):
                newer.append(match.group(1))
    newest = max(newer, key=version_key) if newer else tag
    local_version = read_version(root)
    changes = []
    if pinned_line and commit and commit != pinned.get("upstream_commit"):
        changes.append(f"tag {tag} moved to {commit}")
    if newest != tag:
        changes.append(f"newer upstream tag {newest}")
    if local_version != pinned.get("sevenz_version"):
        changes.append(f"Containerfile reads {local_version}")
    if changes:
        return "UPSTREAM_CHANGED", "; ".join(changes)
    reasons = [x for x in (err, tags_err) if x]
    if reasons:
        return "UPSTREAM_UNAVAILABLE", "partial upstream read: " + " ".join(reasons)
    return "UP_TO_DATE", f"tag {tag} at {commit}, engine {local_version}"


def issue_exists(gh, number_from, author_from):
    result = gh(["issue", "list", "--author", BOT, "--state", "all",
                 "--search", f"{MARKER} in:body", "--json", "number,author"])
    if result.returncode != 0:
        raise RuntimeError("gh issue list failed: " + result.stdout.strip())
    try:
        issues = json.loads(result.stdout)
    except json.JSONDecodeError as error:
        raise RuntimeError("gh issue list returned invalid JSON") from error
    for issue in issues:
        author = issue.get("author") or {}
        if author_from(author) == BOT and number_from(issue):
            return True
    return False


def report(status, detail, catalog, root, runner, gh, create=False):
    if create and status == "UPSTREAM_CHANGED":
        if not issue_exists(gh, lambda i: i.get("number"),
                            lambda a: a.get("login")):
            body = (
                f"Upstream pin comparison: {detail}.\n\n"
                f"Pinned commit: `{catalog['meta'].get('upstream_commit', '')}` "
                f"(tag {catalog['meta'].get('upstream_tag', '')}).\n"
                f"Investigate and update parity/catalog.toml in a reviewed change; "
                f"never bump the pin automatically.\n\n"
                f"<!-- {MARKER}: author-scoped to {BOT} -->\n")
            result = gh(["issue", "create", "--title",
                         "Upstream parity pin needs investigation",
                         "--body", body])
            if result.returncode != 0:
                raise RuntimeError("gh issue create failed: " + result.stdout.strip())
    summary = (f"## Upstream freshness\n\n**{status}**\n\n{detail}\n\n"
               "Report-only: no PR gate and no automatic pin update.\n")
    step = os.environ.get("GITHUB_STEP_SUMMARY")
    if step:
        with open(step, "a") as handle:
            handle.write(summary + "\n")
    output = os.environ.get("GITHUB_OUTPUT")
    if output:
        with open(output, "a") as handle:
            handle.write(f"status={status}\ndetail={detail}\n")
    print(status + ": " + detail)
    return status


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--no-issue", action="store_true")
    args = parser.parse_args()
    catalog = load_catalog()
    status, detail = compare(catalog, ROOT, run)
    if status not in QUALIFIERS:
        raise SystemExit("FAIL: unknown upstream freshness status")
    report(status, detail, catalog, ROOT, run,
           lambda cmd: subprocess.run(["gh", *cmd], text=True,
                                      stdout=subprocess.PIPE,
                                      stderr=subprocess.STDOUT, check=False),
           create=not args.no_issue)
    return 0


if __name__ == "__main__":
    sys.exit(main())
