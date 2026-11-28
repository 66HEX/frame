#!/usr/bin/env python3
"""Prune volatile and workspace-specific artifacts from Cargo target before CI caching."""

import argparse
import os
import re
import shutil
from pathlib import Path

ROOT_SCRATCH_DIRS = frozenset(
    {
        "actionlint",
        "dmgbuild",
        "flathub",
        "media-sdk",
        "release-artifacts",
        "release-files",
        "tools",
    }
)
PROFILE_SCRATCH_DIRS = ("incremental", "examples", "tmp")
WORKSPACE_STEMS = (
    "frame_app",
    "frame_core",
    "frame_media",
    "frame_updater",
    "frame_manifest_signer",
    "xtask",
    "qa_harness",
    "media_integration",
    "gpui_queue",
    "frame",
    "frame_qa",
)
WORKSPACE_PREFIX_RE = re.compile(
    r"^(?:lib)?(?:"
    + "|".join(
        re.escape(variant)
        for stem in WORKSPACE_STEMS
        for variant in {stem, stem.replace("_", "-")}
    )
    + r")(?:-[0-9a-f]+|\.|_|$)",
    re.IGNORECASE,
)


def is_workspace_artifact(name: str) -> bool:
    """Return True if an artifact filename/dirname belongs to a workspace crate."""
    return bool(WORKSPACE_PREFIX_RE.match(name))


def remove_path(path: Path) -> int:
    """Remove a file, symlink, or directory tree and return approximate bytes freed."""
    if not path.exists() and not path.is_symlink():
        return 0
    if path.is_symlink() or path.is_file():
        size = path.stat().st_size if not path.is_symlink() else 0
        path.unlink(missing_ok=True)
        return size
    size = 0
    for root, _, files in os.walk(path, followlinks=False):
        root_path = Path(root)
        for filename in files:
            candidate = root_path / filename
            try:
                if not candidate.is_symlink():
                    size += candidate.stat().st_size
            except OSError:
                pass
    shutil.rmtree(path, ignore_errors=True)
    return size


def iter_profile_dirs(target_dir: Path) -> list[Path]:
    """Find Cargo profile directories like target/debug or target/<triple>/release."""
    profiles: list[Path] = []
    markers = {"deps", "build", ".fingerprint", "incremental"}
    for entry in target_dir.iterdir():
        if not entry.is_dir():
            continue
        if any((entry / marker).is_dir() for marker in markers):
            profiles.append(entry)
            continue
        for nested in entry.iterdir():
            if nested.is_dir() and any((nested / marker).is_dir() for marker in markers):
                profiles.append(nested)
    return profiles


def prune_profile_dir(profile_dir: Path) -> tuple[int, int]:
    """Remove incremental state and workspace-owned outputs from a Cargo profile dir."""
    removed_entries = 0
    freed_bytes = 0

    for subdir in PROFILE_SCRATCH_DIRS:
        candidate = profile_dir / subdir
        if candidate.exists() or candidate.is_symlink():
            freed_bytes += remove_path(candidate)
            removed_entries += 1

    for entry in list(profile_dir.iterdir()):
        if entry.name in {"deps", "build", ".fingerprint", ".rustc_info.json", "CACHEDIR.TAG"}:
            continue
        if (
            entry.name == ".cargo-lock"
            or entry.name.endswith((".exe", ".pdb", ".d", ".dSYM"))
            or is_workspace_artifact(entry.name)
            or entry.is_file()
            or entry.is_symlink()
        ):
            freed_bytes += remove_path(entry)
            removed_entries += 1

    for container_name in (".fingerprint", "build", "deps"):
        container = profile_dir / container_name
        if not container.is_dir():
            continue
        for entry in list(container.iterdir()):
            if is_workspace_artifact(entry.name):
                freed_bytes += remove_path(entry)
                removed_entries += 1

    return removed_entries, freed_bytes


def prune_target_dir(target_dir: Path) -> tuple[int, int]:
    """Prune scratch folders and workspace artifacts under Cargo's target directory."""
    if not target_dir.is_dir():
        return 0, 0

    removed_entries = 0
    freed_bytes = 0

    for entry in list(target_dir.iterdir()):
        if entry.name in ROOT_SCRATCH_DIRS or entry.name.startswith("native-qa"):
            freed_bytes += remove_path(entry)
            removed_entries += 1

    for profile_dir in iter_profile_dirs(target_dir):
        count, size = prune_profile_dir(profile_dir)
        removed_entries += count
        freed_bytes += size

    return removed_entries, freed_bytes


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--target-dir",
        type=Path,
        default=Path("target"),
        help="Path to Cargo target directory (default: target)",
    )
    args = parser.parse_args(argv)
    removed, freed = prune_target_dir(args.target_dir)
    print(
        f"Pruned {removed} entries ({freed / (1024 * 1024):.1f} MiB) from {args.target_dir}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
