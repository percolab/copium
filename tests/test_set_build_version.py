# SPDX-FileCopyrightText: 2026-present Arseny Boykov (Bobronium) <hi@bobronium.me>
#
# SPDX-License-Identifier: MIT
import pytest

from tools.set_build_version import Release
from tools.set_build_version import declared_release
from tools.set_build_version import development_version
from tools.set_build_version import tagged_version
from tools.set_build_version import with_version

MANIFEST = """\
[package]
name = "copium"
version = "0.1.1"
rust-version = "1.75"

[dependencies]
pyo3 = { version = "0.28" }
"""


def test_reads_only_the_package_version() -> None:
    assert declared_release(MANIFEST) == Release(0, 1, 1)


def test_replaces_only_the_package_version() -> None:
    assert with_version(MANIFEST, "0.1.1-dev.7") == MANIFEST.replace('"0.1.1"', '"0.1.1-dev.7"')


def test_matching_tag_builds_the_declared_release() -> None:
    assert tagged_version(Release(0, 1, 1), "v0.1.1") == "0.1.1"


def test_mismatched_tag_is_rejected() -> None:
    with pytest.raises(ValueError, match=r"v0\.2\.0 does not match version 0\.1\.1"):
        tagged_version(Release(0, 1, 1), "v0.2.0")


def test_untagged_commit_builds_a_development_version() -> None:
    assert development_version(Release(0, 1, 1), {"v0.1.0-alpha", "v0.2.0"}, 434) == "0.1.1-dev.434"


def test_development_version_moves_past_released_versions() -> None:
    assert development_version(Release(0, 1, 1), {"v0.1.1", "v0.1.2"}, 440) == "0.1.3-dev.440"
