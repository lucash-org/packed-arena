# PackedArena for Python

Bounded packed expression arenas and structural rewrites, with a Rust core.

```sh
pip install packed-arena
```

The package needs CPython 3.9 or newer. Wheels are available for Linux (glibc 2.28 or newer) and macOS on x86-64 and arm64, and for Windows on x86-64. On other platforms, `pip` compiles the source archive with Rust 1.85 or newer.

```python
from packed_arena import Terms

with Terms(max_terms=10_000) as arena:
    domain = arena.opaque(42)
    body = arena.variable(0)
    abstraction = arena.lambda_(domain, body)
    assert arena[abstraction].free_depth == 0
    result = arena.substitute(body, replacement=domain, fuel=1_000)
    assert result.term == domain
```

`Terms` holds an independent Rust arena, with stable nonnegative IDs and immutable `TermRow` snapshots. `append(tag=..., fields=(a,b,c), shape=..., edges=..., binders=..., flags=...)` accepts caller-defined numeric schemas. The three bit positions mark child references and binder crossings; all child IDs must already exist. Convenience tags are 0 (variable), 1 (opaque), 2 (lambda), and 3 (application). `flags` are caller-owned leaf metadata, propagated through composites.

`lift(term, amount=..., fuel=..., cutoff=0, max_depth=100)` and `substitute(term, replacement=..., fuel=..., max_depth=100)` return immutable `RewriteResult(term, remaining_fuel)`. The caller controls the fuel limit (up to 100,000,000) and recursion limit (up to 100); allocation and cache limits are enforced by the Rust core. Rewrites may retain intermediate rows on failure, and IDs remain stable. `compact=True` opts in to segmented storage; its actual allocated storage is bounded, so requested row counts may not all be reachable. `memory_usage()` reports reserved row capacity plus the native cache estimate, not Python heap or allocator overhead. Bad inputs or exceeded limits raise `TypeError` / `ValueError`; use after close raises `RuntimeError`. Use a context manager or explicitly `close()` to release the native allocation. The arena is mutable and cannot be copied. Calls retain the Python interpreter lock on ordinary GIL-enabled builds; the wrapper is not designed for parallel calls to the same arena. No proof rules or type checking are implemented by this library.

## Development

```sh
cd bindings/python
python -m venv .venv
. .venv/bin/activate
python -m pip install .
python -m unittest discover -s tests -v
```

The [repository](https://github.com/lucash-org/packed-arena) contains the Rust core and the Ruby and JavaScript bindings.
