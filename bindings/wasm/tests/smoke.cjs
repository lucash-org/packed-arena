"use strict";
const assert = require("node:assert/strict");
const path = require("node:path");
const { PackedArena, PackedTerms } = require(path.resolve(process.argv[2]));

function testRows() {
  const arena = new PackedArena(2, 4);
  try {
    assert.equal(arena.append(0, [2, 0xffffffff]), 0);
    const row = arena.row(0);
    assert.deepEqual(row, [2, 0xffffffff]);
    assert(Object.isFrozen(row));
    assert.equal(arena.get(0, 1), 0xffffffff);
    assert.equal(arena.append(1, [0, 8]), 1);
    assert.deepEqual(arena.fold(3, 1, 0, 0, [0, 1]), [2, 1, 0xffffffff]);
    for (const invalid of [-1, 1.5, NaN, Infinity, 4294967296, "0", false]) {
      assert.throws(() => arena.get(invalid, 0));
      assert.throws(() => arena.append(0, [1, invalid]));
    }
    assert.throws(() => arena.append(0, [1]));
    assert.equal(arena.length, 3);
    assert.deepEqual(arena.row(0), row);
  } finally { arena.free(); }
}

function testTerms(makeArena) {
  const arena = makeArena();
  try {
    const v = arena.variable(7, 0);
    const atom = arena.opaque(8, [0, 0xffffffff, 0], 4);
    const node = arena.composite(9, [v, atom, 0], 3, 0);
    assert.deepEqual(arena.row(node), [9, v, atom, 0, 2, 3, 0, 1, 4]);
    const before = arena.row(node);
    const [lifted, remaining] = arena.lift(node, 0, 1, 100, 1000);
    assert(remaining < 1000);
    assert.equal(arena.row(lifted)[7], 2);
    assert.deepEqual(arena.row(node), before);
    const [sub] = arena.substitute(v, atom, 100, 1000);
    assert.equal(sub, atom);
    assert.throws(() => arena.lift(node, 0, 1, 100, 0));
    assert.equal(arena.lift_deep(node, 0, 1, 512, 1000)[0], lifted);
    assert.equal(arena.substitute_deep(v, atom, 512, 1000)[0], atom);
    arena.refresh();
    assert.deepEqual(arena.row(node), before);
  } finally { arena.free(); }
}
testRows();
testTerms(() => new PackedTerms(100));
testTerms(() => PackedTerms.compact(100));
console.log("PackedArena WebAssembly smoke passed");
