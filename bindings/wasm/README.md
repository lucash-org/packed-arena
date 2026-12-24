# PackedArena for JavaScript / WebAssembly

A thin binding over the shared Rust PackedArena crate. The native core owns the
arena, derives term metadata, and implements all bounded structural operations.
The JS entry points accept only exact unsigned 32-bit primitive numbers, with
plain arrays for row fields. Snapshots and rewrite results are detached, frozen
JS arrays. They cannot modify an arena's existing rows. The core's WebAssembly
(32-bit) row storage bounds apply; rewrite fuel is capped at 100 million.

```sh
npm install packed-arena
```

The package supports Node.js 12.17 or newer and current browsers. It includes TypeScript declarations.

## Use

The same ES module code runs in Node.js and in browsers. Call `init` once before you create an arena:

```js
import init, { PackedArena, PackedTerms } from "packed-arena";

await init();

const rows = new PackedArena(2, 100);
rows.append(0, [42, 99]); // 0
rows.row(0); // [42, 99], frozen
rows.free();

const terms = new PackedTerms(1000);
const variable = terms.variable(1, 0);
const constant = terms.opaque(2, [42, 0, 0], 1);
const pair = terms.composite(3, [variable, constant, 0], 0b011, 0);
const [lifted, fuelLeft] = terms.lift(pair, 0, 1, 100, 1000);
console.log(terms.row(lifted), fuelLeft);
terms.free();
```

CommonJS code in Node.js does not need `init`:

```js
const { PackedArena, PackedTerms } = require("packed-arena");
```

In browsers, `init` downloads the `.wasm` file from a URL next to the module. A Vite production build includes that file without extra configuration. Without a bundler, use an import map:

```html
<script type="importmap">
  { "imports": { "packed-arena": "/node_modules/packed-arena/web/packed_arena_wasm.js" } }
</script>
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

## Development

```sh
cargo install wasm-bindgen-cli --version 0.2.130 --locked
bindings/wasm/build-npm.sh dist/npm
```

The build uses Rust 1.81, because newer compilers need WebAssembly features that Node.js 12 to 16 do not have.
