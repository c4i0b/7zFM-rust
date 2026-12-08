#!/usr/bin/env python3
"""Weekly Cargo.lock bump: cargo update, gate, branch, PR. Never merges."""
import datetime
import os
import re
import subprocess
import sys
from pathlib import Path

SUMMARY = re.compile(r"^\s*(Updating|Adding|Removing)\s+\S+\s+v\S+")


def run(cmd, cwd, input_=None):
    print(f"$ {' '.join(cmd)}")
    try:
        return subprocess.run(cmd, cwd=str(cwd), input=input_, text=True,
                              stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT)
    except FileNotFoundError:
        return subprocess.CompletedProcess(cmd, 127,
                                           stdout=f"{cmd[0]}: not found\n")

def git(root, *args):
    return subprocess.run(["git", "-C", str(root), *args],
                          capture_output=True, text=True, check=False)

def summary_lines(text):
    return [line.strip() for line in text.splitlines()
            if SUMMARY.match(line)]

def tail(text, lines=40):
    return "".join(text.splitlines(True)[-lines:])

def write_output(pairs):
    path = os.environ.get("GITHUB_OUTPUT")
    if path:
        with open(path, "a") as fh:
            fh.writelines(f"{name}={value}\n" for name, value in pairs)

def main() -> int:
    root = Path.cwd()
    while not (root / ".git").exists() and root != root.parent:
        root = root.parent
    if not (root / ".git").exists():
        sys.exit("FAIL: not inside a git repository")

    cargo = run(["cargo", "update"], root)
    if cargo.returncode != 0:
        print(tail(cargo.stdout))
        sys.exit("FAIL: cargo update failed")
    print(cargo.stdout)

    changed = {line[3:].strip() for line in
               git(root, "status", "--porcelain").stdout.splitlines()}
    extra = changed - {"Cargo.lock"}
    if extra:
        sys.exit(f"FAIL: worktree dirty beyond Cargo.lock "
                 f"{sorted(extra)}; refusing to bump")
    if "Cargo.lock" not in changed:
        print("nothing to bump")
        return 0

    gate = run(["just", "check"], root)
    if gate.returncode != 0:
        print(tail(gate.stdout))
        sys.exit("FAIL: just check failed; nothing committed, no PR; "
                 "Cargo.lock left dirty for inspection")

    branch = f"bump/{datetime.date.today():%Y%m%d}"
    for args in (("checkout", "-B", branch), ("add", "Cargo.lock")):
        if git(root, *args).returncode != 0:
            sys.exit(f"FAIL: git {args[0]} failed")
    staged = git(root, "diff", "--cached", "--name-only").stdout.split()
    if staged != ["Cargo.lock"]:
        sys.exit(f"FAIL: staged {staged}, expected only Cargo.lock")

    title = "chore: bump dependencies"
    body = ("cargo update:\n" + "\n".join(summary_lines(cargo.stdout))
            + "\n\n```\n"
            + git(root, "diff", "--cached", "--stat").stdout + "```")
    if git(root, "commit", "-m", title, "-m", body).returncode != 0:
        sys.exit("FAIL: git commit failed")
    git(root, "fetch", "--prune", "origin")
    if git(root, "push", "--force-with-lease", "-u", "origin",
           branch).returncode != 0:
        sys.exit("FAIL: git push failed; branch and commit kept")

    pr = run(["gh", "pr", "create", "--title", title, "--body-file", "-"],
             root, body)
    if pr.returncode != 0:
        print(tail(pr.stdout))
        sys.exit("FAIL: gh pr create failed")
    print(pr.stdout)
    write_output((("branch", branch), ("bumped", "true")))
    return 0


if __name__ == "__main__":
    sys.exit(main())
