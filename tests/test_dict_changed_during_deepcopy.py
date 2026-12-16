# SPDX-FileCopyrightText: 2026-present Arseny Boykov (Bobronium) <hi@bobronium.me>
#
# SPDX-License-Identifier: MIT
from __future__ import annotations

import copy as stdlib_copy
import threading
from typing import TYPE_CHECKING

import pytest

import copium

if TYPE_CHECKING:
    from collections.abc import Callable

ITEM_COUNT = 5


class ChangesOwnerWhenCopied:
    def __init__(self, owner: dict, change: Callable[[dict], None]) -> None:
        self.owner = owner
        self.change = change

    def __deepcopy__(self, memo: dict) -> str:
        self.change(self.owner)
        return "copied"


def delete_first(owner: dict) -> None:
    del owner[next(iter(owner))]


def delete_last(owner: dict) -> None:
    owner.popitem()


def replace_first_key(owner: dict) -> None:
    del owner[next(iter(owner))]
    owner["replacement"] = 1


def replace_last_key(owner: dict) -> None:
    owner.popitem()
    owner["replacement"] = 1


def refill(owner: dict) -> None:
    items = list(owner.items())
    owner.clear()
    owner.update(items)


CHANGES = {
    "nothing": lambda _owner: None,
    "clear": dict.clear,
    "add": lambda owner: owner.update(added=1),
    "add several": lambda owner: owner.update(dict.fromkeys(range(100, 200))),
    "replace every value": lambda owner: owner.update(dict.fromkeys(owner, "replaced")),
    "delete first": delete_first,
    "delete last": delete_last,
    "replace first key": replace_first_key,
    "replace last key": replace_last_key,
    "refill": refill,
}


def outcome(
    deepcopy: Callable, change: Callable[[dict], None], position: int, *, as_key: bool
) -> str:
    owner = {}
    for index in range(ITEM_COUNT):
        changes_owner = index == position
        item = ChangesOwnerWhenCopied(owner, change) if changes_owner else f"item {index}"
        key, value = (item, index) if as_key else (index, item)
        owner[key] = value
    try:
        return repr(list(deepcopy(owner).items()))
    except RuntimeError as error:
        return f"RuntimeError: {error}"


@pytest.mark.parametrize("as_key", [False, True], ids=["value", "key"])
@pytest.mark.parametrize("position", range(ITEM_COUNT))
@pytest.mark.parametrize("change", CHANGES.values(), ids=CHANGES)
def test_changed_dict_matches_stdlib(
    change: Callable[[dict], None], position: int, *, as_key: bool
) -> None:
    expected = outcome(stdlib_copy.deepcopy, change, position, as_key=as_key)
    assert outcome(copium.deepcopy, change, position, as_key=as_key) == expected


@pytest.mark.parametrize("inner_changes", [False, True], ids=["unchanged", "changed"])
def test_same_dict_copied_again_while_being_copied(*, inner_changes: bool) -> None:
    def run(deepcopy: Callable) -> str:
        owner = {}

        def copy_again(shared: dict) -> None:
            remaining = dict(shared)
            remaining.pop("self", None)
            deepcopy(remaining)
            if inner_changes:
                shared["added"] = 1

        owner["self"] = ChangesOwnerWhenCopied(owner, copy_again)
        owner["last"] = [1]
        try:
            return repr(deepcopy(owner))
        except RuntimeError as error:
            return f"RuntimeError: {error}"

    assert run(copium.deepcopy) == run(stdlib_copy.deepcopy)


def test_dict_changed_by_another_thread() -> None:
    shared = {index: [index] for index in range(200)}
    stop = threading.Event()

    def keep_changing() -> None:
        number = 0
        while not stop.is_set():
            shared[f"extra {number % 50}"] = [number]
            shared.pop(f"extra {(number + 25) % 50}", None)
            number += 1

    writers = [threading.Thread(target=keep_changing) for _ in range(2)]
    for writer in writers:
        writer.start()
    try:
        for _ in range(500):
            try:
                copied = copium.deepcopy(shared)
            except RuntimeError as error:
                assert "during iteration" in str(error)  # noqa: PT017
            else:
                assert all(copied[index] == [index] for index in range(200) if index in copied)
    finally:
        stop.set()
        for writer in writers:
            writer.join()


def test_nested_dicts() -> None:
    nested = {"leaf": [1]}
    for _ in range(500):
        nested = {"nested": nested}
    copied = copium.deepcopy(nested)
    for _ in range(500):
        assert copied is not nested
        copied, nested = copied["nested"], nested["nested"]
    assert copied == {"leaf": [1]}
    assert copied["leaf"] is not nested["leaf"]
