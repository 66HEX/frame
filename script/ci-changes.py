#!/usr/bin/env python3
"""Fail-closed change detection for GitHub Actions CI, website, and CodeQL jobs."""

import argparse
import json
import os
import re
import subprocess
import sys

OUTPUT_KEYS = (
    "native",
    "website",
    "codeql_rust",
    "codeql_website",
    "workflows",
)
ZERO_SHA = "0" * 40
HEX_SHA_RE = re.compile(r"^[0-9a-f]{40}$")
NON_NATIVE_WORKFLOWS = frozenset(
    {
        ".github/workflows/website.yml",
        ".github/workflows/codeql.yml",
        ".github/workflows/dependency-review.yml",
        ".github/workflows/hevc-runtime-comparison.yml",
        ".github/workflows/native-qa.yml",
    }
)
ROOT_DOC_FILES = frozenset(
    {
        ".github/CODEOWNERS",
        ".github/FUNDING.yml",
    }
)


def is_doc_only_path(path: str) -> bool:
    """Return True only for pure top-level documentation or GitHub template files."""
    if "/" not in path and path.endswith(".md"):
        return True
    if path in ROOT_DOC_FILES:
        return True
    return path.startswith(
        (".github/ISSUE_TEMPLATE/", ".github/PULL_REQUEST_TEMPLATE/")
    )


def classify_paths(paths: list[str] | None) -> dict[str, bool]:
    """Classify changed paths into workflow execution flags, failing closed on empty/None."""
    all_true = {key: True for key in OUTPUT_KEYS}
    if not paths:
        return all_true

    normalized = []
    for raw in paths:
        path = raw.replace("\\", "/")
        while path.startswith("./"):
            path = path[2:]
        if path:
            normalized.append(path)
    if not normalized:
        return all_true

    flags = {key: False for key in OUTPUT_KEYS}
    for path in normalized:
        if path == "script/ci-changes.py":
            return all_true

        if path == "website" or path.startswith("website/"):
            flags["website"] = True
            flags["codeql_website"] = True
            filename = path.rsplit("/", 1)[-1]
            if path.endswith(".rs") or filename in {"Cargo.toml", "Cargo.lock"}:
                flags["codeql_rust"] = True
            continue

        if is_doc_only_path(path):
            continue

        if path.startswith(".github/workflows/"):
            flags["workflows"] = True
            if path == ".github/workflows/website.yml":
                flags["website"] = True
            elif path == ".github/workflows/codeql.yml":
                flags["codeql_rust"] = True
                flags["codeql_website"] = True
            elif path not in NON_NATIVE_WORKFLOWS:
                flags["native"] = True
            continue

        flags["native"] = True
        flags["codeql_rust"] = True
        if path == ".github/dependabot.yml" or path.startswith("tooling/xtask/"):
            flags["workflows"] = True

    return flags


def git_changed_paths(
    event_name: str, before_sha: str | None = None
) -> list[str] | None:
    """Collect changed repository paths for pull_request or push events; None fails closed."""
    try:
        if event_name == "pull_request":
            for rev in ("HEAD^1", "HEAD^2"):
                probe = subprocess.run(
                    ["git", "rev-parse", "--verify", "--quiet", rev],
                    capture_output=True,
                )
                if probe.returncode != 0:
                    print(
                        f"::warning::Missing {rev} on pull_request checkout; running all checks.",
                        file=sys.stderr,
                    )
                    return None
            diff_args = ["git", "diff", "--name-only", "-z", "HEAD^1", "HEAD"]
        elif event_name == "push":
            before = (before_sha or "").strip().lower()
            if not HEX_SHA_RE.fullmatch(before) or before == ZERO_SHA:
                return None
            probe = subprocess.run(
                ["git", "cat-file", "-e", f"{before}^{{commit}}"],
                capture_output=True,
            )
            if probe.returncode != 0:
                subprocess.run(
                    ["git", "fetch", "--no-tags", "--depth=1", "origin", before],
                    capture_output=True,
                )
                probe = subprocess.run(
                    ["git", "cat-file", "-e", f"{before}^{{commit}}"],
                    capture_output=True,
                )
                if probe.returncode != 0:
                    print(
                        f"::warning::Could not resolve base commit {before}; running all checks.",
                        file=sys.stderr,
                    )
                    return None
            diff_args = ["git", "diff", "--name-only", "-z", before, "HEAD"]
        else:
            return None

        diff = subprocess.run(diff_args, capture_output=True)
        if diff.returncode != 0:
            print(
                "::warning::git diff failed during change detection; running all checks.",
                file=sys.stderr,
            )
            return None
        paths = [
            entry
            for entry in diff.stdout.decode("utf-8", errors="surrogateescape").split("\0")
            if entry
        ]
        return paths or None
    except Exception as exc:  # noqa: BLE001 - intentional fail-closed guard
        print(
            f"::warning::Change detection failed ({exc}); running all checks.",
            file=sys.stderr,
        )
        return None


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--event",
        default=os.environ.get("GITHUB_EVENT_NAME", ""),
        help="GitHub Actions event name",
    )
    parser.add_argument(
        "--before",
        default=os.environ.get("CI_BEFORE_SHA", ""),
        help="Base commit SHA for push events",
    )
    parser.add_argument(
        "--github-output",
        nargs="?",
        const=None,
        default="",
        help="Optional path to append key=value outputs (defaults to GITHUB_OUTPUT env var when passed as a flag)",
    )
    args = parser.parse_args(argv)

    paths = git_changed_paths(args.event, args.before)
    flags = classify_paths(paths)
    rendered = {key: ("true" if flags[key] else "false") for key in OUTPUT_KEYS}

    output_path = (
        os.environ.get("GITHUB_OUTPUT", "")
        if args.github_output is None
        else args.github_output
    )
    if output_path:
        with open(output_path, "a", encoding="utf-8") as handle:
            for key in OUTPUT_KEYS:
                handle.write(f"{key}={rendered[key]}\n")

    print(json.dumps(rendered, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
