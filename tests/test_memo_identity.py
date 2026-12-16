# SPDX-FileCopyrightText: 2026-present Arseny Boykov (Bobronium) <hi@bobronium.me>
#
# SPDX-License-Identifier: MIT
from __future__ import annotations

import copy as stdlib_copy
import random
import weakref
from typing import TYPE_CHECKING, Any

import pytest

import copium

if TYPE_CHECKING:
    from collections.abc import Callable

pytestmark = pytest.mark.parametrize(
    "deepcopy", [stdlib_copy.deepcopy, copium.deepcopy], ids=["stdlib", "copium"]
)

FILLER_COUNTS = [0, 1, 7, 8, 9, 31, 32, 33, 1000]


class Node:
    pass


class Replacement:
    pass


def fillers(count: int) -> list:
    return [[index] for index in range(count)]


@pytest.mark.parametrize("count", FILLER_COUNTS)
def test_shared_objects_stay_shared(deepcopy: Callable, count: int) -> None:
    shared = [[1], {"key": 1}, {2}, ([3],), bytearray(b"4"), Node()]
    copied = deepcopy([shared, fillers(count), list(shared), fillers(count), shared])
    assert copied[0] is copied[4]
    for first, second, original in zip(copied[0], copied[2], shared, strict=True):
        assert first is second
        assert first is not original


@pytest.mark.parametrize("count", FILLER_COUNTS)
def test_only_child_reached_through_another_object(deepcopy: Callable, count: int) -> None:
    class CopiesChildOf:
        def __init__(self, owner: Any) -> None:
            self.owner = owner

        def __deepcopy__(self, memo: Any) -> CopiesChildOf:
            return CopiesChildOf(deepcopy(self.owner["child"], memo))

    owner = {"child": [1]}
    copied = deepcopy([owner, fillers(count), CopiesChildOf(owner)])
    assert copied[2].owner is copied[0]["child"]


@pytest.mark.parametrize("count", FILLER_COUNTS)
def test_child_moved_after_it_was_copied(deepcopy: Callable, count: int) -> None:
    class MovesChild:
        def __deepcopy__(self, memo: Any) -> MovesChild:
            destination.append(source.pop())
            return self

    source, destination = [[1]], [[2]]
    copied = deepcopy([source, fillers(count), MovesChild(), destination])
    assert copied[0][0] is copied[3][1]


def test_child_reached_through_weak_reference(deepcopy: Callable) -> None:
    class CopiesReferent:
        def __init__(self, reference: Any) -> None:
            self.reference = reference

        def __deepcopy__(self, memo: Any) -> CopiesReferent:
            return CopiesReferent(deepcopy(self.reference(), memo))

    nodes = [Node()]
    copied = deepcopy([nodes, CopiesReferent(weakref.ref(nodes[0]))])
    assert copied[1].reference is copied[0][0]


@pytest.mark.parametrize("count", FILLER_COUNTS)
def test_memo_entry_set_for_only_child(deepcopy: Callable, count: int) -> None:
    class ReplacesChild:
        def __init__(self) -> None:
            self.child = [1]
            self.fillers = fillers(count)

        def __deepcopy__(self, memo: Any) -> dict:
            memo[id(self.child)] = replacement
            return deepcopy(self.__dict__, memo)

    replacement = Replacement()
    assert deepcopy([ReplacesChild()])[0]["child"] is replacement


def test_memo_entry_deleted_for_shared_child(deepcopy: Callable) -> None:
    class ForgetsShared:
        def __deepcopy__(self, memo: Any) -> ForgetsShared:
            del memo[id(shared)]
            return self

    shared = [1]
    copied = deepcopy([shared, shared, ForgetsShared(), shared, shared])
    assert copied[0] is copied[1]
    assert copied[1] is not copied[3]
    assert copied[3] is copied[4]


def test_memo_cleared_midway(deepcopy: Callable) -> None:
    class ClearsMemo:
        def __deepcopy__(self, memo: Any) -> ClearsMemo:
            memo.clear()
            return self

    shared = [1]
    copied = deepcopy([shared, *fillers(20), ClearsMemo(), shared, *fillers(20), shared])
    assert copied[0] == copied[-1] == [1]
    assert copied[0] is not copied[-1]
    assert copied[22] is copied[-1]


def test_kept_originals_cleared_midway(deepcopy: Callable) -> None:
    class DropsKeptOriginals:
        def __deepcopy__(self, memo: Any) -> DropsKeptOriginals:
            memo[id(memo)].clear()
            return self

    owner = {"child": [1]}
    copied = deepcopy([owner, [2], DropsKeptOriginals(), owner["child"], owner])
    assert copied[0] is copied[4]
    assert copied[0]["child"] is copied[3]


def test_memo_set_by_method_matches_returned_copy(deepcopy: Callable) -> None:
    class RegistersItself:
        def __init__(self) -> None:
            self.owner: Any = None

        def __deepcopy__(self, memo: Any) -> RegistersItself:
            copied = memo[id(self)] = RegistersItself()
            copied.owner = deepcopy(self.owner, memo)
            return copied

    original = RegistersItself()
    original.owner = [original]
    copied = deepcopy([original, original])
    assert copied[0] is copied[1]
    assert copied[0].owner[0] is copied[0]


def test_memo_holds_every_copy(deepcopy: Callable) -> None:
    class ReadsMemo:
        def __deepcopy__(self, memo: Any) -> list:
            return [memo[id(original)] for original in originals if id(original) in memo]

    originals = fillers(100)
    copied = deepcopy([*originals, ReadsMemo()])
    assert all(first is second for first, second in zip(copied, copied[-1], strict=False))
    assert len(copied[-1]) == len(originals)


def test_failed_copy_can_be_retried(deepcopy: Callable) -> None:
    class FailsOnce:
        failed = False

        def __deepcopy__(self, memo: Any) -> str:
            if not FailsOnce.failed:
                FailsOnce.failed = True
                raise ValueError
            return "copied"

    class Retries:
        def __init__(self, value: Any) -> None:
            self.value = value

        def __deepcopy__(self, memo: Any) -> Any:
            with pytest.raises(ValueError):
                deepcopy(self.value, memo)
            memo.pop(id(self.value), None) if isinstance(memo, dict) else None
            return deepcopy(self.value, memo)

    failing = [[1], FailsOnce(), [2]]
    assert deepcopy([Retries(failing), failing])[0] == [[1], "copied", [2]]


def random_graph(generator: random.Random) -> Any:
    made: list[Any] = [[]]

    def pick() -> Any:
        if generator.random() < 0.3:
            return generator.choice([1, "text", None, 2.5, int, len])
        return generator.choice(made[-5:] if generator.random() < 0.7 else made)

    def make() -> Any:
        kind = generator.randrange(5)
        if kind == 0:
            return [pick() for _ in range(generator.randrange(5))]
        if kind == 1:
            return {index: pick() for index in range(generator.randrange(5))}
        if kind == 2:
            return tuple(pick() for _ in range(generator.randrange(4)))
        if kind == 3:
            node = Node()
            node.first, node.second = pick(), pick()
            return node
        return {(index, "text") for index in range(generator.randrange(3))}

    for _ in range(generator.randrange(1, 120)):
        made.append(make())
    for mutable in made:
        if isinstance(mutable, list) and generator.random() < 0.3:
            mutable.append(pick())
    return made if generator.random() < 0.5 else made[-1]


def shape(root: Any) -> list:
    number_by_id: dict[int, int] = {}
    described = []
    pending = [root]
    kept = []
    while pending:
        value = pending.pop()
        kept.append(value)
        if id(value) in number_by_id:
            described.append(number_by_id[id(value)])
            continue
        if isinstance(value, (list, tuple)):
            children = list(value)
        elif isinstance(value, dict):
            children = list(value.values())
        elif isinstance(value, Node):
            children = [value.__dict__]
        else:
            described.append(repr(value))
            continue
        number_by_id[id(value)] = len(number_by_id)
        described.append((type(value).__name__, len(children)))
        pending.extend(children)
    return described


@pytest.mark.parametrize("seed", range(200))
def test_random_graph_keeps_its_shape(deepcopy: Callable, seed: int) -> None:
    graph = random_graph(random.Random(seed))
    assert shape(deepcopy(graph)) == shape(stdlib_copy.deepcopy(graph))
