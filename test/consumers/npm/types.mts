import init, { PackedArena, PackedTerms } from "packed-arena";

await init();
const rows: PackedArena = new PackedArena(2, 10);
const id: number = rows.append(0, [1, 2]);
const row: readonly number[] = rows.row(id);
const terms: PackedTerms = PackedTerms.compact(row.length);
terms.free();
