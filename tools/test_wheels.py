# SPDX-FileCopyrightText: 2026-present Arseny Boykov (Bobronium) <hi@bobronium.me>
#
# SPDX-License-Identifier: MIT
"""
Usage in CI, with the wheels in dist/:

    python tools/test_wheels.py 3.14 3.14t
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from types import MappingProxyType
from typing import TYPE_CHECKING
from typing import NamedTuple

if TYPE_CHECKING:
    from collections.abc import Iterator
    from collections.abc import Mapping

WHEELS = "dist"
SHUFFLE_SEEDS = "ABCD"
CPYTHON_REPOSITORY = "https://github.com/python/cpython"


class Command(NamedTuple):
    title: str
    arguments: tuple[str, ...]
    environment: Mapping[str, str] = MappingProxyType({})


def install_commands(version: str) -> Iterator[Command]:
    yield Command(
        "Create test environment",
        ("uv", "sync", "--python", version, "--extra", "test", "--no-install-project"),
    )
    yield Command(
        "Install wheel",
        ("uv", "pip", "install", "--no-index", "--find-links", WHEELS, "copium"),
    )


def copium_test_commands() -> Iterator[Command]:
    pytest = ("uv", "run", "--no-sync", "pytest", "tests/")
    yield Command("Test", (*pytest, "-vvv"))
    for seed in SHUFFLE_SEEDS:
        yield Command(
            f"Test shuffled with seed {seed}",
            (*pytest, "-v", "--random-order", f"--random-order-seed={seed}"),
        )


def cpython_test_commands(version: str, checkout: Path) -> Iterator[Command]:
    branch = version.removesuffix("t")
    yield Command(
        "Download CPython tests",
        (
            *("git", "clone", "--depth=1", "--filter=blob:none", "--sparse"),
            *("--branch", branch, CPYTHON_REPOSITORY, str(checkout)),
        ),
    )
    yield Command(
        "Select CPython tests",
        ("git", "-C", str(checkout), "sparse-checkout", "set", "Lib/test"),
    )
    test_copy = ("uv", "run", "--no-sync", "python", "-m", "unittest", "test.test_copy", "-v")
    patched = {"COPIUM_PATCH_ENABLE": "1", "PYTHONPATH": str(checkout / "Lib")}
    yield Command("Test CPython test_copy (patched)", test_copy, patched)
    yield Command(
        "Test CPython test_copy (patched, dict memo)",
        test_copy,
        {**patched, "COPIUM_USE_DICT_MEMO": "1"},
    )


def commands(version: str, workspace: Path) -> Iterator[Command]:
    yield from install_commands(version)
    yield from copium_test_commands()
    yield from cpython_test_commands(version, checkout=workspace / "cpython")


def succeeds(version: str, command: Command, environment: Mapping[str, str]) -> bool:
    print(f"::group::Python {version}: {command.title}", flush=True)
    completed = subprocess.run(
        command.arguments, env={**environment, **command.environment}, check=False
    )
    print("::endgroup::", flush=True)
    if completed.returncode != 0:
        print(f"::error::Python {version}: {command.title} failed", flush=True)
    return completed.returncode == 0


def wheel_passes(version: str, inherited_environment: Mapping[str, str]) -> bool:
    with TemporaryDirectory(ignore_cleanup_errors=True) as directory:
        workspace = Path(directory)
        virtual_environment = str(workspace / "venv")
        environment = {
            **inherited_environment,
            "UV_PROJECT_ENVIRONMENT": virtual_environment,
            "VIRTUAL_ENV": virtual_environment,
        }
        return all(
            succeeds(version, command, environment) for command in commands(version, workspace)
        )


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("versions", nargs="+", metavar="version")
    results = [wheel_passes(version, os.environ) for version in parser.parse_args().versions]
    sys.exit(0 if all(results) else 1)


if __name__ == "__main__":
    main()
