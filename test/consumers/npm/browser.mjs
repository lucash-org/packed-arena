import init, { PackedArena, PackedTerms } from "packed-arena";
import { exercise } from "./suite.mjs";

try {
  await init();
  document.body.dataset.result = exercise({ PackedArena, PackedTerms });
} catch (error) {
  document.body.dataset.result = `failed: ${error.stack}`;
}
