"""Bounded term arenas backed by the same Rust core as the other bindings."""

import sys
from dataclasses import dataclass
from typing import Literal

from ._native import MAX_DEPTH, MAX_FUEL, NativeArena

__all__ = ["MAX_DEPTH", "MAX_FUEL", "MemoryUsage", "RewriteResult", "TermRow", "Terms"]

Shape = Literal["variable", "opaque", "composite"]
_SHAPES = ("variable", "opaque", "composite")
_U32 = (1 << 32) - 1
_SLOTS = {"slots": True} if sys.version_info >= (3, 10) else {}


def _integer(value: int, name: str, maximum: int = _U32) -> int:
    if type(value) is not int:
        raise TypeError(f"{name} must be an int")
    if not 0 <= value <= maximum:
        raise ValueError(f"{name} must be between 0 and {maximum}")
    return value


@dataclass(frozen=True, **_SLOTS)
class TermRow:
    tag: int
    fields: tuple[int, int, int]
    shape: Shape
    edges: int
    binders: int
    free_depth: int
    flags: int


@dataclass(frozen=True, **_SLOTS)
class RewriteResult:
    term: int
    remaining_fuel: int


@dataclass(frozen=True, **_SLOTS)
class MemoryUsage:
    row_bytes: int
    cache_bytes_estimate: int

    @property
    def total(self) -> int:
        return self.row_bytes + self.cache_bytes_estimate


class Terms:
    """An arena with stable source IDs and bounded structural rewrites."""

    def __init__(self, max_terms: int, *, compact: bool = False):
        if type(compact) is not bool:
            raise TypeError("compact must be a bool")
        self._native = NativeArena(_integer(max_terms, "max_terms"), compact)

    def __len__(self) -> int:
        return len(self._native)

    @property
    def count(self) -> int:
        return len(self)

    @property
    def closed(self) -> bool:
        return self._native.closed()

    def close(self) -> None:
        self._native.close()

    def __enter__(self):
        if self.closed:
            raise RuntimeError("arena is closed")
        return self

    def __exit__(self, *_):
        self.close()

    def __copy__(self):
        raise TypeError("arenas cannot be copied")

    def __deepcopy__(self, _memo):
        raise TypeError("arenas cannot be copied")

    def append(self, *, tag: int, fields: tuple[int, int, int], shape: Shape,
               edges: int = 0, binders: int = 0, flags: int = 0) -> int:
        if type(shape) is not str or shape not in _SHAPES:
            raise ValueError("unknown shape")
        if type(fields) not in (tuple, list) or len(fields) != 3:
            raise TypeError("fields must be a tuple or list of three ints")
        return self._native.append(
            _integer(tag, "tag"), tuple(_integer(f, "field") for f in fields),
            (_SHAPES.index(shape), _integer(edges, "edges", 7),
             _integer(binders, "binders", 7), _integer(flags, "flags")),
        )

    def variable(self, index: int) -> int:
        return self.append(tag=0, fields=(index, 0, 0), shape="variable")

    def opaque(self, value: int, *, flags: int = 0) -> int:
        return self.append(tag=1, fields=(value, 0, 0), shape="opaque", flags=flags)

    def lambda_(self, domain: int, body: int) -> int:
        return self.append(tag=2, fields=(domain, body, 0), shape="composite", edges=3, binders=2)

    def application(self, callee: int, argument: int) -> int:
        return self.append(tag=3, fields=(callee, argument, 0), shape="composite", edges=3)

    def read(self, term: int) -> TermRow:
        tag, fields, shape, edges, binders, depth, flags = self._native.row(_integer(term, "term"))
        return TermRow(tag, fields, _SHAPES[shape], edges, binders, depth, flags)

    __getitem__ = read

    def lift(self, term: int, *, amount: int, fuel: int, max_depth: int = MAX_DEPTH,
             cutoff: int = 0) -> RewriteResult:
        return RewriteResult(*self._native.lift(
            (_integer(term, "term"), _integer(cutoff, "cutoff"), _integer(amount, "amount"),
             _integer(max_depth, "max_depth", MAX_DEPTH)), _integer(fuel, "fuel", MAX_FUEL),
        ))

    def substitute(self, term: int, *, replacement: int, fuel: int,
                   max_depth: int = MAX_DEPTH) -> RewriteResult:
        return RewriteResult(*self._native.substitute(
            (_integer(term, "term"), _integer(replacement, "replacement"),
             _integer(max_depth, "max_depth", MAX_DEPTH)), _integer(fuel, "fuel", MAX_FUEL),
        ))

    def memory_usage(self) -> MemoryUsage:
        return MemoryUsage(*self._native.memory_usage())
