# PackedArena

[![crates.io](https://img.shields.io/crates/v/packed-arena)](https://crates.io/crates/packed-arena)
[![RubyGems](https://img.shields.io/gem/v/packed_arena)](https://rubygems.org/gems/packed_arena)
[![PyPI](https://img.shields.io/pypi/v/packed-arena)](https://pypi.org/project/packed-arena/)
[![npm](https://img.shields.io/npm/v/packed-arena)](https://www.npmjs.com/package/packed-arena)
[![CI](https://github.com/lucash-org/packed-arena/actions/workflows/ci.yml/badge.svg)](https://github.com/lucash-org/packed-arena/actions/workflows/ci.yml)

Bounded, packed arenas for structural expressions (Lucash, Rust, Ruby, Python, and JavaScript) and [dense floating-point rows](#floating-point-rows-rust-and-ruby) (Rust and Ruby).

For repeated numeric aggregation, the Ruby binding supports sums, weighted sums, and dot products across selected rows. See the [numeric rows benchmark](#numeric-rows-benchmark) and [Classifier's published Bayes inference comparison](https://github.com/cardmagic/classifier/blob/v3.3.0/docs/packed-inference.md#experimental-comparison) for a real application of the row API.

The library originated in [Lucash](https://github.com/lucash-org/lucash)'s `std:terms`, and the Lucash package uses that module. The Ruby, Python, and WebAssembly bindings use one dependency-free Rust core. The fixed arena stores immutable rows of seven unsigned 32-bit words instead of one object per expression. The optional segmented compact layout uses four words for common rows and a lossless seven-word escape for wider rows. Both return exact original logical fields and stable IDs; the default stays fixed. The Ruby gem uses fixed storage; Rust, Python, and WebAssembly also offer optional compact storage. Deep rewrites are available from Rust and WebAssembly. This is a structural library, not a type checker, proof checker or general-purpose garbage collector.

## Install

| Language | Command | Minimum version |
| --- | --- | --- |
| Rust | `cargo add packed-arena` | Rust 1.57 |
| Ruby | `gem install packed_arena` | CRuby 3.1 |
| Python | `pip install packed-arena` | CPython 3.9 |
| JavaScript | `npm install packed-arena` | Node.js 12.17 |
| Lucash | `lv add gh:lucash-org/packed-arena` | Lucash 0.8.0 |

One release publishes every package from the same Git commit with the same version.

### Tested platforms

| Package | Platforms that CI tests |
| --- | --- |
| Rust crate | Linux x86-64, macOS arm64, Windows x86-64 |
| Precompiled gems (Ruby 3.1 to 4.0) | Linux x86-64 and arm64 with glibc 2.28 or newer, macOS 15 and 26 on arm64 and x86-64 |
| Python wheels (`abi3`, Python 3.9 or newer) | Linux x86-64 and arm64 with glibc 2.28 or newer, macOS arm64 and x86-64, Windows x86-64 |
| npm package | Node.js 12.17 to 26, Chromium, Firefox, WebKit |
| Lucash package | Linux and macOS on arm64 and x86-64 |

On other platforms, `gem` and `pip` compile the source package. This needs Rust 1.85 or newer. A gem compilation also needs RubyGems 3.4 or newer, a C toolchain, and libclang. RubyGems does not check the glibc version. If Linux has glibc older than 2.17, use `gem install packed_arena --platform ruby`.

## Rust

```rust
use packed_arena::PackedArena;

fn main() -> Result<(), String> {
    let mut arena = PackedArena::new(2, 100_000)?;
    let child = arena.append(0, &[42, 0])?;
    let parent = arena.append(1, &[child, 7])?;
    assert_eq!(arena.row(parent)?, &[child, 7]);
    Ok(())
}
```

For expression-specific structural transformations, use `PackedTerms`.

## Python

The [Python binding](bindings/python/README.md) uses the same Rust implementation, with fixed or compact storage and immutable Python row snapshots.

```python
from packed_arena import Terms

with Terms(max_terms=10_000) as arena:
    domain = arena.opaque(42)
    body = arena.variable(0)
    abstraction = arena.lambda_(domain, body)
    assert arena[abstraction].free_depth == 0
```

## JavaScript / WebAssembly

The [WebAssembly binding](bindings/wasm/README.md) supports Node.js and browsers from one package. It has exact bounded IDs, detached immutable snapshots, and explicit resource limits.

```js
import init, { PackedArena } from "packed-arena";

await init();
const arena = new PackedArena(2, 1000);
arena.append(0, [42, 99]);
console.log(arena.row(0)); // [42, 99]
arena.free();
```

## Lucash

The Lucash library is strongly typed. It uses `std:terms`, which Lucash includes, so it needs no native package.

```bash
# typed: strong
import * as arena from "gh:lucash-org/packed-arena@^0"

arena.open 100000
const domain: arena.TermId = arena.opaque(7)
const bound: arena.TermId = arena.variable(0)
const body: arena.TermId = arena.application(bound, domain)
const term: arena.TermId = arena.lambda(domain, body)
const row: arena.TermRow = arena.read(term)
echo "${row[kind]} ${row[freeDepth]}" # lambda 0

const free: arena.TermId = arena.variable(1)
const shifted: arena.RewriteResult = arena.lift(free, 2, 100)
echo "${shifted[remainingFuel]}" # 99
arena.close
```

The functions are `open`, `close`, `count`, `variable`, `opaque`, `lambda`, `application`, `lift`, `substitute`, and `read`. Each function has a contract for its arguments and its result. Lucash checks the contracts on every call, and a wrong argument stops the script with status 2 at the line of the call. An error from the arena, such as a full arena or no fuel, also stops the script with status 2. `std:terms` clamps a larger `maxDepth`, but this library rejects it.

- `open` accepts 1 to 76,695,844 rows.
- An index is 0 to 4,294,967,294. A payload, an amount, and a cutoff are 0 to 4,294,967,295.
- `fuel` accepts 0 to 100,000,000, and `maxDepth` accepts 0 to 100.

A shell has only one arena, and `std:terms` and this library share it. Do not call the library in a command substitution, because a subshell cannot use the arena.

## Ruby

The gem supports CRuby 3.1 or newer. It does not support other Ruby engines.

```ruby
require "packed_arena"

PackedArena::Terms.open(max_terms: 100_000) do |arena|
  domain = arena.opaque(7)
  bound = arena.variable(0)
  body = arena.application(bound, domain)
  term = arena.lambda(domain, body)

  p arena[term].kind        # => :lambda
  p arena[term].free_depth  # => 0
  p arena.count             # => 4

  free = arena.variable(1)
  shifted = arena.lift(free, amount: 2, fuel: 100)
  p arena[shifted.term].left  # => 3
  p shifted.remaining_fuel   # => 99
end
```

`PackedArena::Terms.new(max_terms:)` also works without a block; call `close` when finished, or let Ruby collect the arena. IDs are integers scoped to their original arena. Do not pass IDs between arenas. Rows and returned field arrays are immutable. Inputs must be exact Integers; invalid IDs, malformed schemas, limits and overflow raise an exception. Rewrites may append valid intermediate rows before failing (not transactional). The native row budget is 2 GiB on 64-bit targets or 64 MiB on 32-bit, excluding memo/cache capacity, with no allocation of the maximum up front. At 28 bytes per fixed row, the largest `max_terms` is 76,695,844 on 64-bit targets or 2,396,745 on 32-bit; a larger value raises `ArgumentError`. Calls use Ruby's GVL.

### Rewrite limits

- `fuel` accepts 0 to `PackedArena::Terms::MAX_FUEL` (100,000,000). A rewrite holds the GVL until it stops.
- `max_depth` accepts 0 to `PackedArena::Terms::MAX_DEPTH` (100).

A value outside these ranges raises `RangeError`. The Rust core and `std:terms` keep their own limits: they clamp a larger depth limit instead of raising an error. The ceiling is 100 for `lift_bounded` and `substitute_bounded`, and 512 for `lift_deep_bounded` and `substitute_deep_bounded`.

### Storage layouts in Rust

`PackedTerms::new` selects the fixed layout, and `PackedTerms::new_compact` selects the compact one. Both use the same row budget.

- The fixed layout rejects a maximum that cannot fit in the budget when you create the arena.
- The compact layout accepts up to 100,000,000 rows on 64-bit targets. A row takes 16 bytes, or 44 bytes if it needs an escape. The budget covers the storage that is allocated, so an append can fail before the maximum row count.

### Native memory

The extension tells Ruby about the native memory of each arena. `ObjectSpace.memsize_of` for the internal native object shows the same count. Ruby's GC uses the count as memory pressure.

- The row count is the exact reserved capacity.
- The cache count is an estimate from the capacity of the two memo tables.
- Neither count includes allocator overhead or short-lived copies during growth.
- `close` releases the memory and the count immediately.
- For an arena that you do not close, Ruby releases the memory some time after a GC run.

Use the block form of `open` to release a large arena at a known time.

### Compile the gem from source

`gem install packed_arena --platform ruby` compiles the extension. On macOS, this fails if the path of the gem directory contains a symbolic link. For example, use `/private/tmp` and not `/tmp`.

Advanced callers can append their own tags and fields, with a variable, opaque or composite shape:

```ruby
PackedArena::Terms.open(max_terms: 100) do |arena|
  child = arena.opaque(10, flags: 4)
  node = arena.append(tag: 42, fields: [child, 0, 0], shape: :composite, edges: 1)
  p arena[node].flags # => 4
end
```

`edges` identifies fields containing prior row IDs; `binders` is a subset marking fields beneath an additional binder. Caller-defined tags remain uninterpreted. `lift` and `substitute` use explicit fuel and a bounded recursion depth. The core preserves source row identities and memoizes completed structural rewrites within fixed cache budgets.

## Floating-point rows (Rust and Ruby)

Use a separate numeric arena for finite, immutable Float64 records rather than interpreting numbers as expression nodes. The core shares PackedArena's bounded storage; each value is stored losslessly as two 32-bit words.

```ruby
require "packed_arena"

PackedArena::FloatRows.open(columns: 2, max_rows: 100_000) do |rows|
  a = rows.add(1.2, 3.4)
  b = rows.add(2.1, 4.2)

  p rows[a]          # => [1.2, 3.4]
  p rows.sum(a, b, a) # => [4.5, 11.0]
  p rows.weighted_sum(ids: [a, b], weights: [2.0, 1.0]) # => [4.5, 11.0]
  p rows.dot_products([1.0, 1.0], ids: [a, b])         # => [4.6, 6.300000000000001]
end
```

Think of it as an append-only spreadsheet: `add` returns a row ID, and `sum` adds the selected rows column by column. IDs are local to their arena, including repeated IDs. No unrelated rows are scanned. Each result is a detached, frozen Ruby array. Use `append(array)`, `gather_rows(ids, span = 1)`, or `sum_rows(ids, span = 1)` for callers that already have arrays or store fixed-size logical records as adjacent physical rows. A span of two selects two contiguous rows for each ID and treats their columns as one wider record. Empty sums return zeros, empty gathers return an empty array. `weighted_sum(ids:, weights:)` scales each selected row by its corresponding finite Float weight, and `dot_products(query, ids:)` returns one similarity score per selected row. Dot product query length must equal the logical record width. Both accept an optional `span:` keyword and reject nonfinite results.

Width is 1–8 doubles per row, exactly 8 bytes per cell before allocation overhead. Every append requires exact finite Ruby Float values; invalid widths, nonfinite values, IDs and exhausted limits fail without mutating storage. The limits are the same as for the raw packed arena: 100,000,000 rows, and 2 GiB on 64-bit or 64 MiB on 32-bit, whichever is reached first. Each selection is limited to 4,096 physical rows and span 1–32. Column sums preserve selection order using compensated summation and reject nonfinite results; they are not arbitrary-precision or a replacement for BLAS. Ruby reports native allocation to its GC; use the block form or `close` to release rows on demand. Calls hold the GVL. The original Terms API is unchanged.

The Rust core offers the same operations as `packed_arena::FloatRows::new(columns, max_rows)`, `append(&[f64])`, `row(id)`, `gather_rows(&[u32], span)`, `sum_rows(&[u32], span)`, `weighted_sum_rows(&[u32], &[f64], span)`, and `dot_products(&[u32], &[f64], span)`. The Ruby API is the first language binding for these numeric rows; Python, WASM and Lucash bindings continue to expose their existing structural APIs.

## Test

```sh
# From repository root:
cargo test --locked
gem build packed_arena.gemspec --output packed_arena.gem
gem install --local packed_arena.gem
for test_file in test/*_test.rb; do ruby "$test_file"; done
(cd bindings/lucash/test && lv sync && lvx lest)
```

## Numeric rows benchmark

Run `ruby benchmark/float_rows.rb` with the gem installed (or `ruby -Ilib benchmark/float_rows.rb` after building the source extension). This checks exact equality against Ruby arrays for 3,000 deterministic selections, then reports median of five runs for sums, weighted sums and dot products. The memory figure covers retained row storage rather than total process RSS. It is a microbenchmark, not a general claim about BLAS or application performance.

## Storage benchmark

From the repository root, after installing the gem, run `ruby benchmark/storage.rb packed 1000000` and `ruby benchmark/storage.rb ruby 1000000` in separate processes. On macOS, `/usr/bin/time -l` adds peak RSS; on Linux use `/usr/bin/time -v`. The Ruby baseline deliberately builds raw frozen seven-word arrays and does not validate inputs or perform rewrites.

On a Mac Studio (Apple Silicon, CRuby 4.0.10), three alternating runs storing one million records produced median times of 0.121 s packed versus 0.122 s raw Ruby, and median peak RSS of 47.7 MiB versus 111.8 MiB. PackedArena allocated 51 Ruby objects during the measured operation versus 1,000,012 for raw Ruby. This is a storage microbenchmark with synthetic data, not a claim about end-to-end application or rewrite speed.

## Release

A `v*` tag starts the [release workflow](.github/workflows/release.yml). No manual upload is necessary.

1. Run `python3 release/versions.py bump MAJOR.MINOR.PATCH`. This changes every manifest.
2. Open a pull request with the change, and merge it after CI passes.
3. Tag the merge commit on `main`, and push the tag:

   ```sh
   version="$(python3 release/versions.py show)"
   git tag -a "v$version" -m "Version $version"
   git push origin "v$version"
   ```

4. Wait for the workflow to finish. It creates the GitHub release only after every registry serves the tested files and the installation tests pass.

The tag also publishes the Lucash package, because Lucash installs packages from Git tags. This occurs before the workflow runs its tests, so tag only a commit that passed CI on `main`. If a tagged version is defective, add it to `retract` in `lucash.toml` and release a new version.

The workflow tests and publishes the same files. `SHA256SUMS` and `release.json` on the GitHub release record their checksums and commit. To check the origin of a file, run `gh attestation verify FILE --repo lucash-org/packed-arena`.

If a publish job fails, correct the cause and use **Re-run failed jobs**. The workflow compares checksums, uploads only the absent files, and stops if a published file is different. Do not use **Re-run all jobs** after a partial publication, because a new build can have different checksums. If the source must change, release a new version.

Each registry trusts only the `release.yml` workflow and the `release` environment of this repository. That environment accepts only `v*` tags, and a repository rule prevents changes to those tags. GitHub stores no long-lived registry token.
