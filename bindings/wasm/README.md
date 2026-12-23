# PackedArena for JavaScript / WebAssembly

A thin binding over the shared Rust PackedArena crate. The native core owns the
arena, derives term metadata, and implements all bounded structural operations.
The JS entry points accept only exact unsigned 32-bit primitive numbers, with
plain arrays for row fields. Snapshots and rewrite results are detached, frozen
JS arrays. They cannot modify an arena's existing rows. The core's WebAssembly
(32-bit) row storage bounds apply; rewrite fuel is capped at 100 million.

Build with Rust 1.95+ and the exact matching wasm-bindgen CLI (0.2.130):

```sh
cd bindings/wasm
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
cargo build --locked --release --target wasm32-unknown-unknown
wasm-bindgen --target nodejs --out-dir pkg/node target/wasm32-unknown-unknown/release/packed_arena_wasm.wasm
node tests/smoke.cjs pkg/node/packed_arena_wasm.js
wasm-bindgen --target web --out-dir pkg/web target/wasm32-unknown-unknown/release/packed_arena_wasm.wasm
node tests/web-smoke.mjs pkg/web
```

Node:

```js
const { PackedArena, PackedTerms } = require("./pkg/node/packed_arena_wasm.js");
const rows = new PackedArena(2, 100);
rows.append(0, [42, 99]);  // 0
rows.row(0);              // [42, 99], frozen
rows.free();

const terms = new PackedTerms(1000);
const v = terms.variable(1, 0);
const constant = terms.opaque(2, [42, 0, 0], 1);
const pair = terms.composite(3, [v, constant, 0], 0b011, 0);
const [lifted, fuelLeft] = terms.lift(pair, 0, 1, 100, 1000);
console.log(terms.row(lifted), fuelLeft);
terms.free();
```

In browsers, serve the generated web directory over HTTP and initialize once:

```js
import init, { PackedArena } from "./pkg/web/packed_arena_wasm.js";
await init();
const arena = new PackedArena(2, 100);
arena.append(0, [42, 99]);
console.log(arena.row(0));
arena.free();
```

## API

- `PackedArena(width, maximum)`: `length`, `append(edges, fields)`,
  `row(id)`, `get(id, column)`, `fold(edges, binders, depth, flags, children)`.
  Fold returns `[id, depth, flags]`.
- `PackedTerms(maximum)` (fixed rows) or `PackedTerms.compact(maximum)`:
  `length`, `variable(tag, index)`, `opaque(tag, fields, flags)`,
  `composite(tag, fields, edges, binders)`, `row(id)`, `refresh()`,
  `lift(id, cutoff, amount, depth, fuel)`,
  `substitute(id, replacement, depth, fuel)`, plus explicit
  iterative `lift_deep` and `substitute_deep` with the same argument lists.
  The core clamps ordinary recursion to 100 levels and explicit deep traversal
  to 512. A rewrite returns `[resultId, remainingFuel]` on success. As with
  the Rust core, a failed rewrite may leave newly created immutable rows.
- A term row is `[tag, field0, field1, field2, shape, edges, binders, freeDepth, flags]`.
  Shapes: 0 variable, 1 opaque, 2 composite. Edge and binder bits select
  among the three fields. Opaque/composite fields contain exactly three words.
- Invalid inputs and exhausted limits throw JavaScript errors. Both arena
  classes expose the generated `free()` method for deterministic cleanup.

This is a structural library, not a proof checker. It does not interpret tags
as proof rules or claim that terms are logically valid.
