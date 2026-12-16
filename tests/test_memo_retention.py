# SPDX-FileCopyrightText: 2026-present Arseny Boykov (Bobronium) <hi@bobronium.me>
#
# SPDX-License-Identifier: MIT
from __future__ import annotations

import copy as stdlib_copy
import gc
import time
from typing import Any

import pytest

import copium

SMALL = {"city": "x", "geo": {"lat": 1.0, "lng": 2.0}}


def seconds_per_small_copy() -> float:
    copies = 2_000

    def measure() -> float:
        started = time.perf_counter()
        for _ in range(copies):
            copium.deepcopy(SMALL)
        return (time.perf_counter() - started) / copies

    return min(measure() for _ in range(7))


@pytest.mark.parametrize("large_count", [1_000, 10_000, 100_000])
def test_small_copy_stays_fast_after_large_one(large_count: int) -> None:
    before = seconds_per_small_copy()
    copium.deepcopy({index: {"tags": ["a"], "geo": {"lat": 1.0}} for index in range(large_count)})
    deadline = time.monotonic() + 10
    while (after := seconds_per_small_copy()) >= before * 4 and time.monotonic() < deadline:
        time.sleep(0.1)
    assert after < before * 4


class ReportsMemo:
    def __init__(self, memo_id: int | None = None, memo_length: int | None = None) -> None:
        self.memo_id = memo_id
        self.memo_length = memo_length

    def __deepcopy__(self, memo: Any) -> ReportsMemo:
        return ReportsMemo(id(memo), len(memo))


class KeepsMemo:
    def __init__(self, memo: Any = None) -> None:
        self.memo = memo

    def __deepcopy__(self, memo: Any) -> KeepsMemo:
        return KeepsMemo(memo)


def test_memo_is_reused_by_next_copy() -> None:
    first = copium.deepcopy(ReportsMemo())
    second = copium.deepcopy(ReportsMemo())
    assert first.memo_id == second.memo_id


class CallsStandardCopy:
    def __init__(self, value: Any) -> None:
        self.value = value

    def __deepcopy__(self, memo: Any) -> CallsStandardCopy:
        return CallsStandardCopy(stdlib_copy.deepcopy(self.value, memo))


def count_memos_left_for_collector() -> int:
    return sum(type(tracked) is copium.memo for tracked in gc.get_objects())


def test_memo_passed_to_standard_copy_is_reused() -> None:
    gc.collect()
    gc.disable()
    try:
        before = count_memos_left_for_collector()
        for _ in range(10):
            copium.deepcopy(CallsStandardCopy([1, [2, 3]]))
        assert count_memos_left_for_collector() == before
    finally:
        gc.enable()


def test_kept_originals_outlive_the_copy() -> None:
    class KeepsOriginals:
        def __init__(self, originals: Any = None) -> None:
            self.originals = originals

        def __deepcopy__(self, memo: Any) -> KeepsOriginals:
            return KeepsOriginals(memo[id(memo)])

    first = [1]
    kept = copium.deepcopy([first, KeepsOriginals()])[1].originals
    copium.deepcopy([[2], [3]])
    assert any(original is first for original in kept)


def test_kept_memo_is_not_reused() -> None:
    kept = copium.deepcopy(KeepsMemo())
    assert copium.deepcopy(ReportsMemo()).memo_id != id(kept.memo)


@pytest.mark.parametrize("large_count", [1_000, 200_000])
def test_memo_is_empty_for_next_copy(large_count: int) -> None:
    copium.deepcopy([[] for _ in range(large_count)])
    assert copium.deepcopy(ReportsMemo()).memo_length == 0
