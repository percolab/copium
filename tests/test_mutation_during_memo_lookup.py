# SPDX-FileCopyrightText: 2026-present Arseny Boykov (Bobronium) <hi@bobronium.me>
#
# SPDX-License-Identifier: MIT
from __future__ import annotations

from collections import UserDict
from typing import TYPE_CHECKING, Any

import pytest

import copium

if TYPE_CHECKING:
    from collections.abc import Callable


class EmptiesSourceWhenRead(UserDict):
    def __init__(self, source: Any, read_to_empty_at: int) -> None:
        super().__init__()
        self.source = source
        self.reads_left = read_to_empty_at

    def empty_source_in_time(self) -> None:
        self.reads_left -= 1
        if self.reads_left == 0:
            self.source.clear()
            self.reused_memory = [[None] * size for size in range(1, 60)]

    def __contains__(self, key: object) -> bool:
        self.empty_source_in_time()
        return super().__contains__(key)

    def get(self, key: Any, default: Any = None) -> Any:
        self.empty_source_in_time()
        return super().get(key, default)


SOURCES = {
    "list of lists": lambda: [[index, [index]] for index in range(3)],
    "list of integers": lambda: [10**20 + index for index in range(3)],
    "list of tuples": lambda: [(index, [index]) for index in range(3)],
    "dict values": lambda: {index: [index, [index]] for index in range(3)},
    "dict keys": lambda: {(index, "key"): [index] for index in range(3)},
    "large integer keys": lambda: {10**20 + index: [index] for index in range(3)},
    "set": lambda: {(index, "item") for index in range(3)},
}


@pytest.mark.parametrize("read_to_empty_at", range(1, 12))
@pytest.mark.parametrize("make_source", SOURCES.values(), ids=SOURCES)
def test_source_emptied_by_memo_lookup(
    make_source: Callable[[], Any], read_to_empty_at: int
) -> None:
    source = make_source()
    memo = EmptiesSourceWhenRead(source, read_to_empty_at)
    try:
        copied = copium.deepcopy(source, memo)
    except RuntimeError as error:
        assert "during iteration" in str(error)
    else:
        assert repr(copied)
