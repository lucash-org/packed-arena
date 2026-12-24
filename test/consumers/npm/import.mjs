import init, { PackedArena, PackedTerms } from "packed-arena";
import { exercise } from "./suite.mjs";

init().then(() => {
  console.log(`${exercise({ PackedArena, PackedTerms })}: import, Node.js ${process.version}`);
});
