"""Tests for fail-closed CI path classification."""

import importlib.util
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).resolve().parents[1] / "ci-changes.py"
SPEC = importlib.util.spec_from_file_location("ci_changes", SCRIPT)
assert SPEC and SPEC.loader
ci_changes = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = ci_changes
SPEC.loader.exec_module(ci_changes)


class CiChangesTests(unittest.TestCase):
    def test_empty_or_none_fails_closed(self):
        expected = {key: True for key in ci_changes.OUTPUT_KEYS}
        self.assertEqual(ci_changes.classify_paths(None), expected)
        self.assertEqual(ci_changes.classify_paths([]), expected)
        self.assertEqual(ci_changes.classify_paths([""]), expected)

    def test_website_only_skips_native_and_rust_codeql(self):
        self.assertEqual(
            ci_changes.classify_paths(
                ["website/src/pages/index.astro", "website/pnpm-lock.yaml"]
            ),
            {
                "native": False,
                "website": True,
                "codeql_rust": False,
                "codeql_website": True,
                "workflows": False,
            },
        )

    def test_website_rust_helper_triggers_rust_codeql(self):
        self.assertEqual(
            ci_changes.classify_paths(["website/scripts/capture-frame-docs.rs"]),
            {
                "native": False,
                "website": True,
                "codeql_rust": True,
                "codeql_website": True,
                "workflows": False,
            },
        )

    def test_root_docs_only_skip_heavy_pipelines(self):
        self.assertEqual(
            ci_changes.classify_paths(
                ["README.md", ".github/CODEOWNERS", ".github/ISSUE_TEMPLATE/bug.yml"]
            ),
            {
                "native": False,
                "website": False,
                "codeql_rust": False,
                "codeql_website": False,
                "workflows": False,
            },
        )

    def test_nested_crate_markdown_does_not_skip_native(self):
        self.assertEqual(
            ci_changes.classify_paths(["frame-app/src/theme/README.md"]),
            {
                "native": True,
                "website": False,
                "codeql_rust": True,
                "codeql_website": False,
                "workflows": False,
            },
        )

    def test_rust_app_changes_run_native_and_rust_codeql_only(self):
        self.assertEqual(
            ci_changes.classify_paths(["frame-app/src/app/mod.rs"]),
            {
                "native": True,
                "website": False,
                "codeql_rust": True,
                "codeql_website": False,
                "workflows": False,
            },
        )

    def test_xtask_changes_run_native_codeql_and_workflows(self):
        self.assertEqual(
            ci_changes.classify_paths(["tooling/xtask/src/main.rs"]),
            {
                "native": True,
                "website": False,
                "codeql_rust": True,
                "codeql_website": False,
                "workflows": True,
            },
        )

    def test_website_workflow_alone_checks_website_and_workflows_without_native(self):
        flags = ci_changes.classify_paths([".github/workflows/website.yml"])
        self.assertEqual(
            flags,
            {
                "native": False,
                "website": True,
                "codeql_rust": False,
                "codeql_website": False,
                "workflows": True,
            },
        )

    def test_ci_changes_script_itself_forces_all_checks(self):
        self.assertEqual(
            ci_changes.classify_paths(["script/ci-changes.py"]),
            {key: True for key in ci_changes.OUTPUT_KEYS},
        )

    def test_schedule_or_dispatch_fails_closed(self):
        self.assertIsNone(ci_changes.git_changed_paths("schedule"))
        self.assertIsNone(ci_changes.git_changed_paths("workflow_dispatch"))

    def test_push_zero_sha_fails_closed(self):
        self.assertIsNone(ci_changes.git_changed_paths("push", "0" * 40))

    def test_pull_request_missing_parent_fails_closed(self):
        with mock.patch.object(
            ci_changes.subprocess,
            "run",
            return_value=mock.Mock(returncode=1, stdout=b""),
        ):
            self.assertIsNone(ci_changes.git_changed_paths("pull_request"))

    def test_cli_github_output_flag_without_value_uses_env(self):
        with tempfile.TemporaryDirectory() as tmp:
            output_file = Path(tmp) / "github_output.txt"
            with mock.patch.dict(
                os.environ,
                {"GITHUB_OUTPUT": str(output_file)},
                clear=False,
            ), mock.patch.object(
                ci_changes,
                "git_changed_paths",
                return_value=["website/src/pages/index.astro"],
            ):
                exit_code = ci_changes.main(["--github-output"])

            self.assertEqual(exit_code, 0)
            written = output_file.read_text(encoding="utf-8")
            self.assertIn("native=false\n", written)
            self.assertIn("website=true\n", written)
            self.assertIn("codeql_rust=false\n", written)
            self.assertIn("codeql_website=true\n", written)
            self.assertIn("workflows=false\n", written)
