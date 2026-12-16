# SPDX-FileCopyrightText: 2026-present Arseny Boykov (Bobronium) <hi@bobronium.me>
#
# SPDX-License-Identifier: MIT
from __future__ import annotations

import threading
from typing import Any

import pytest

import copium


class CopiesInReduce:
    def __reduce__(self) -> tuple:
        copium.deepcopy(["unrelated"])
        return CopiesInReduce, ()


class CopiesInSetstate:
    def __reduce__(self) -> tuple:
        return CopiesInSetstate, (), {"state": [1]}

    def __setstate__(self, state: dict) -> None:
        copium.deepcopy(["unrelated"])


class CopiesWhenDeleted:
    def __del__(self) -> None:
        copium.deepcopy([[index] for index in range(100)])


class DropsTemporaryState:
    def __reduce__(self) -> tuple:
        return DropsTemporaryState, (), {"temporary": [CopiesWhenDeleted()]}

    def __setstate__(self, state: dict) -> None:
        pass


@pytest.mark.parametrize("nested", [CopiesInReduce, CopiesInSetstate, DropsTemporaryState])
def test_shared_object_stays_shared(nested: type) -> None:
    shared = [1]
    copied = copium.deepcopy([shared, nested(), shared])
    assert copied[0] is copied[2]
    assert copied[0] is not shared


@pytest.mark.parametrize("nested", [CopiesInReduce, CopiesInSetstate, DropsTemporaryState])
def test_recursive_list_points_to_its_copy(nested: type) -> None:
    recursive: list[Any] = [nested()]
    recursive.append(recursive)
    copied = copium.deepcopy(recursive)
    assert copied[1] is copied


def test_copies_while_previous_copy_is_cleaned_up() -> None:
    for _ in range(50):
        copied = copium.deepcopy([DropsTemporaryState() for _ in range(20)])
        assert len(copied) == 20


class ReportsMemo:
    def __init__(self, memo_id: int | None = None) -> None:
        self.memo_id = memo_id

    def __deepcopy__(self, memo: Any) -> ReportsMemo:
        return ReportsMemo(id(memo))


def test_finished_threads_do_not_keep_their_memo() -> None:
    thread_count = 300
    memo_ids = []

    def copy_in_thread() -> None:
        memo_ids.append(copium.deepcopy(ReportsMemo()).memo_id)

    for _ in range(thread_count):
        thread = threading.Thread(target=copy_in_thread)
        thread.start()
        thread.join()

    assert len(memo_ids) == thread_count
    assert len(set(memo_ids)) < thread_count / 2
