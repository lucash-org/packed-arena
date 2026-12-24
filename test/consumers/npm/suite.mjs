export function exercise({ PackedArena, PackedTerms }) {
  const check = (expected, actual) => {
    if (JSON.stringify(expected) !== JSON.stringify(actual)) {
      throw new Error(`expected ${JSON.stringify(expected)}, got ${JSON.stringify(actual)}`);
    }
  };

  const rows = new PackedArena(2, 1000);
  rows.append(0, [42, 99]);
  check([42, 99], rows.row(0));
  rows.free();

  for (const terms of [new PackedTerms(1000), PackedTerms.compact(1000)]) {
    const variable = terms.variable(1, 0);
    const constant = terms.opaque(2, [42, 0, 0], 1);
    const pair = terms.composite(3, [variable, constant, 0], 0b011, 0);

    const [lifted, remaining] = terms.lift(pair, 0, 2, 100, 1000);
    check(true, remaining < 1000);
    check(2, terms.row(terms.row(lifted)[1])[1]);

    const [replaced] = terms.substitute(pair, constant, 100, 1000);
    check([constant, constant, 0], terms.row(replaced).slice(1, 4));
    check([variable, constant, 0], terms.row(pair).slice(1, 4));
    terms.free();
  }
  return "packed-arena JavaScript consumer passed";
}
