# SPDX-FileCopyrightText: 2026-present Arseny Boykov (Bobronium) <hi@bobronium.me>
#
# SPDX-License-Identifier: MIT
"""
Usage in CI, before building a wheel or an sdist:

    python tools/set_build_version.py
"""

from __future__ import annotations

import os
import re
import subprocess
from pathlib import Path
from typing import TYPE_CHECKING
from typing import NamedTuple

if TYPE_CHECKING:
    from collections.abc import Collection

CARGO_MANIFEST = Path("Cargo.toml")
PACKAGE_VERSION = re.compile(r'^version = "(\d+)\.(\d+)\.(\d+)"$', re.MULTILINE)


class Release(NamedTuple):
    major: int
    minor: int
    patch: int

    def __str__(self) -> str:
        return f"{self.major}.{self.minor}.{self.patch}"

    @property
    def tag(self) -> str:
        return f"v{self}"

    def next_patch(self) -> Release:
        return self._replace(patch=self.patch + 1)


def declared_release(manifest: str) -> Release:
    """
    >>> declared_release('version = "0.1.1"')
    Release(major=0, minor=1, patch=1)
    """
    (version,) = PACKAGE_VERSION.findall(manifest)
    return Release(*map(int, version))


def with_version(manifest: str, version: str) -> str:
    """
    >>> with_version('version = "0.1.1"', "0.1.1-dev.434")
    'version = "0.1.1-dev.434"'
    """
    return PACKAGE_VERSION.sub(f'version = "{version}"', manifest)


def tagged_version(declared: Release, pushed_tag: str) -> str:
    """
    >>> tagged_version(Release(0, 1, 1), "v0.1.1")
    '0.1.1'
    """
    if pushed_tag != declared.tag:
        raise ValueError(f"Tag {pushed_tag} does not match version {declared} in {CARGO_MANIFEST}")
    return str(declared)


def development_version(
    declared: Release, existing_tags: Collection[str], commit_count: int
) -> str:
    """
    >>> development_version(Release(0, 1, 1), {"v0.1.0"}, 434)
    '0.1.1-dev.434'
    >>> development_version(Release(0, 1, 1), {"v0.1.0", "v0.1.1"}, 440)
    '0.1.2-dev.440'
    """
    upcoming = declared
    while upcoming.tag in existing_tags:
        upcoming = upcoming.next_patch()
    return f"{upcoming}-dev.{commit_count}"


def git(*arguments: str) -> str:
    return subprocess.run(
        ["git", *arguments], check=True, capture_output=True, text=True
    ).stdout.strip()


def main() -> None:
    manifest = CARGO_MANIFEST.read_text(encoding="utf-8")
    declared = declared_release(manifest)
    if os.environ.get("GITHUB_REF_TYPE") == "tag":
        version = tagged_version(declared, os.environ["GITHUB_REF_NAME"])
    else:
        version = development_version(
            declared,
            existing_tags=git("tag", "--list").splitlines(),
            commit_count=int(git("rev-list", "--count", "HEAD")),
        )
    CARGO_MANIFEST.write_text(with_version(manifest, version), encoding="utf-8")
    print(f"Building version {version}")


if __name__ == "__main__":
    main()
