import packedArena = require("packed-arena");

const rows: packedArena.PackedArena = new packedArena.PackedArena(2, 10);
rows.free();
