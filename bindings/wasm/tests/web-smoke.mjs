import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const pkg = resolve(process.argv[2]);
const { default: init, PackedArena, PackedTerms } = await import(
  pathToFileURL(resolve(pkg, "packed_arena_wasm.js")).href
);
await init({
  module_or_path: readFileSync(resolve(pkg, "packed_arena_wasm_bg.wasm")),
});
const arena = new PackedArena(2, 20);
const terms = new PackedTerms(20);
try {
  arena.append(0, [42, 99]);
  assert.deepEqual(arena.row(0), [42, 99]);
  const v = terms.variable(1, 0);
  assert.equal(terms.row(v)[7], 1);
} finally {
  arena.free();
  terms.free();
}
console.log("PackedArena web-target ESM smoke passed");
