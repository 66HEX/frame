"""Tests for Cargo target cache pruning."""

import importlib.util
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "ci-cargo-cache.py"
SPEC = importlib.util.spec_from_file_location("ci_cargo_cache", SCRIPT)
assert SPEC and SPEC.loader
ci_cargo_cache = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = ci_cargo_cache
SPEC.loader.exec_module(ci_cargo_cache)


class CiCargoCacheTests(unittest.TestCase):
    def test_prunes_workspace_and_scratch_while_keeping_external_deps(self):
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp) / "target"
            (target / "media-sdk" / "archives").mkdir(parents=True)
            (target / "actionlint").mkdir(parents=True)
            (target / "native-qa-x86_64").mkdir(parents=True)
            (target / "CACHEDIR.TAG").write_text("Signature")

            debug = target / "debug"
            (debug / "incremental").mkdir(parents=True)
            (debug / "incremental" / "foo").write_bytes(b"inc")
            (debug / "examples").mkdir(parents=True)
            (debug / "frame-qa.exe").write_bytes(b"bin")
            (debug / ".cargo-lock").write_bytes(b"")
            (debug / ".rustc_info.json").write_text("{}")

            for container in (".fingerprint", "build"):
                (debug / container / "frame_app-0123456789abcdef").mkdir(parents=True)
                (debug / container / "frame-app-0123456789abcdef").mkdir(parents=True)
                (debug / container / "tokio-fedcba9876543210").mkdir(parents=True)

            (debug / "deps").mkdir(parents=True)
            (debug / "deps" / "libframe_core-abc123.rlib").write_bytes(b"core")
            (debug / "deps" / "frame_app-def456.exe").write_bytes(b"app")
            (debug / "deps" / "libgpui-999999.rlib").write_bytes(b"gpui")
            (debug / "deps" / "libtokio-111111.rlib").write_bytes(b"tokio")

            triple_release = target / "x86_64-pc-windows-msvc" / "release"
            (triple_release / "deps").mkdir(parents=True)
            (triple_release / "deps" / "frame-111111.exe").write_bytes(b"rel")
            (triple_release / "deps" / "libserde-222222.rlib").write_bytes(b"serde")
            (triple_release / "frame.exe").write_bytes(b"top-rel")

            ci_cargo_cache.prune_target_dir(target)

            self.assertTrue((target / "CACHEDIR.TAG").is_file())
            self.assertFalse((target / "media-sdk").exists())
            self.assertFalse((target / "actionlint").exists())
            self.assertFalse((target / "native-qa-x86_64").exists())
            self.assertFalse((debug / "incremental").exists())
            self.assertFalse((debug / "examples").exists())
            self.assertFalse((debug / "frame-qa.exe").exists())
            self.assertTrue((debug / ".rustc_info.json").is_file())

            self.assertFalse((debug / ".fingerprint" / "frame_app-0123456789abcdef").exists())
            self.assertFalse((debug / "build" / "frame-app-0123456789abcdef").exists())
            self.assertTrue((debug / ".fingerprint" / "tokio-fedcba9876543210").is_dir())
            self.assertTrue((debug / "build" / "tokio-fedcba9876543210").is_dir())

            self.assertFalse((debug / "deps" / "libframe_core-abc123.rlib").exists())
            self.assertFalse((debug / "deps" / "frame_app-def456.exe").exists())
            self.assertTrue((debug / "deps" / "libgpui-999999.rlib").is_file())
            self.assertTrue((debug / "deps" / "libtokio-111111.rlib").is_file())

            self.assertFalse((triple_release / "frame.exe").exists())
            self.assertFalse((triple_release / "deps" / "frame-111111.exe").exists())
            self.assertTrue((triple_release / "deps" / "libserde-222222.rlib").is_file())

    def test_missing_target_dir_is_a_noop(self):
        with tempfile.TemporaryDirectory() as tmp:
            removed, freed = ci_cargo_cache.prune_target_dir(Path(tmp) / "missing")
            self.assertEqual((removed, freed), (0, 0))
