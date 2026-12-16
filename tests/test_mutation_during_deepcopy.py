# SPDX-FileCopyrightText: 2026-present Arseny Boykov (Bobronium) <hi@bobronium.me>
#
# SPDX-License-Identifier: MIT
from __future__ import annotations

import gc
from functools import partial
from typing import TYPE_CHECKING

import pytest

import copium

if TYPE_CHECKING:
    from collections.abc import Callable


def reuse_freed_memory() -> list[tuple]:
    gc.collect()
    return [tuple(object() for _ in range(3)) for _ in range(2000)]


class MutatesWhenCopied:
    def __init__(self, mutate: Callable[[], None]) -> None:
        self.mutate = mutate

    def __deepcopy__(self, memo: dict) -> str:
        self.mutate()
        self.reused_memory = reuse_freed_memory()
        return "copied"


class MutatesWhenReduced:
    def __init__(self, mutate: Callable[[], None]) -> None:
        self.mutate = mutate

    def __reduce_ex__(self, protocol: int) -> tuple:
        self.mutate()
        reuse_freed_memory()
        return list, (["rebuilt"],)


def test_tuple_outlives_the_list_that_dropped_it() -> None:
    owner = []
    owner.append((MutatesWhenCopied(owner.clear), ["second"], ["third"]))
    assert copium.deepcopy(owner) == [("copied", ["second"], ["third"])]


def test_tuple_outlives_the_dict_that_dropped_it() -> None:
    owner = {}
    drop_and_grow = partial(owner.update, key=None, added=None)
    owner["key"] = (MutatesWhenCopied(drop_and_grow), ["second"], ["third"])
    with pytest.raises(RuntimeError, match="changed size during iteration"):
        copium.deepcopy(owner)


def test_object_outlives_the_list_that_dropped_it() -> None:
    owner = []
    owner.append(MutatesWhenReduced(owner.clear))
    assert copium.deepcopy(owner) == [["rebuilt"]]
