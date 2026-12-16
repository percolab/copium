# SPDX-FileCopyrightText: 2026-present Arseny Boykov (Bobronium) <hi@bobronium.me>
#
# SPDX-License-Identifier: MIT
from __future__ import annotations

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
    after = seconds_per_small_copy()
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


def test_kept_memo_is_not_reused() -> None:
    kept = copium.deepcopy(KeepsMemo())
    assert copium.deepcopy(ReportsMemo()).memo_id != id(kept.memo)


@pytest.mark.parametrize("large_count", [1_000, 200_000])
def test_memo_is_empty_for_next_copy(large_count: int) -> None:
    copium.deepcopy([[] for _ in range(large_count)])
    assert copium.deepcopy(ReportsMemo()).memo_length == 0
