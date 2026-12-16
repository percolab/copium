# SPDX-FileCopyrightText: 2026-present Arseny Boykov (Bobronium) <hi@bobronium.me>
#
# SPDX-License-Identifier: MIT
from __future__ import annotations

import builtins
import copy as stdlib_copy
import sys

import pytest

import copium

pytestmark = pytest.mark.skipif(sys.version_info < (3, 15), reason="frozendict is new in 3.15")

frozendict = getattr(builtins, "frozendict", None)

MEMOS = pytest.mark.parametrize("memo", [None, {}], ids=["native-memo", "dict-memo"])


def test_copy_returns_the_same_object() -> None:
    original = frozendict(a=[1])
    assert copium.copy(original) is original


@MEMOS
@pytest.mark.parametrize("items", [{}, {"a": 1}, {"a": [1, 2], (1, 2): {"b": {3}}}])
def test_deepcopy_matches_stdlib(items: dict, memo: dict | None) -> None:
    original = frozendict(items)
    copied = copium.deepcopy(original, memo)
    expected = stdlib_copy.deepcopy(original)

    assert type(copied) is frozendict
    assert copied == expected == original
    assert (copied is original) == (expected is original)
    assert list(copied) == list(original)


@MEMOS
def test_deepcopy_copies_values(memo: dict | None) -> None:
    original = frozendict(a=[1])
    copied = copium.deepcopy(original, memo)
    assert copied["a"] is not original["a"]


@MEMOS
def test_shared_frozendict_is_copied_once(memo: dict | None) -> None:
    shared = frozendict(a=[1])
    first, second = copium.deepcopy([shared, shared], memo)
    assert first is second
    assert first is not shared


@MEMOS
def test_recursive_frozendict(memo: dict | None) -> None:
    original = frozendict(children=[])
    original["children"].append(original)
    copied = copium.deepcopy(original, memo)
    assert copied is not original
    assert copied["children"][0] is copied


@MEMOS
def test_recursive_list_inside_frozendict(memo: dict | None) -> None:
    children = []
    children.append(frozendict(children=children))
    copied = copium.deepcopy(children, memo)
    assert copied is not children
    assert copied[0]["children"] is copied


def test_subclass_keeps_its_type_and_attributes() -> None:
    class Tagged(frozendict):
        pass

    original = Tagged(a=[1])
    original.tag = ["tag"]
    copied = copium.deepcopy(original)
    expected = stdlib_copy.deepcopy(original)

    assert type(copied) is type(expected) is Tagged
    assert copied == expected
    assert copied["a"] is not original["a"]
    assert copied.tag == expected.tag
    assert copied.tag is not original.tag


@pytest.mark.parametrize("failing_position", ["key", "value"])
def test_failing_item_propagates_the_error(failing_position: str) -> None:
    class Uncopyable:
        def __deepcopy__(self, memo: dict) -> None:
            raise RuntimeError("cannot copy")

    items = {Uncopyable(): 1} if failing_position == "key" else {"a": [1], "b": Uncopyable()}
    with pytest.raises(RuntimeError, match="cannot copy"):
        copium.deepcopy(frozendict(items))
