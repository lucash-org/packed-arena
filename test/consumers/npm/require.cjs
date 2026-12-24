"use strict";

const assert = require("assert").strict;
const { PackedArena, PackedTerms } = require("packed-arena");
const { version } = require("packed-arena/package.json");

assert.equal(version, process.env.EXPECTED_VERSION);
import("./suite.mjs").then(({ exercise }) => {
  console.log(`${exercise({ PackedArena, PackedTerms })}: require, ${version}, Node.js ${process.version}`);
});
