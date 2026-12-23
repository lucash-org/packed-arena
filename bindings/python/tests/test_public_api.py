import copy
import unittest
from dataclasses import FrozenInstanceError

from packed_arena import Terms, MAX_DEPTH, MAX_FUEL


class TermsTests(unittest.TestCase):
    def test_immutable_rows_and_binders_in_both_layouts(self):
        for compact in (False, True):
            with self.subTest(compact=compact), Terms(100, compact=compact) as arena:
                domain = arena.opaque(99, flags=4)
                variable = arena.variable(0)
                root = arena.lambda_(domain, variable)
                self.assertEqual((domain, variable, root), (0, 1, 2))
                row = arena[root]
                self.assertEqual((row.tag, row.free_depth, row.flags), (2, 0, 4))
                self.assertEqual(row.fields, (0, 1, 0))
                with self.assertRaises(FrozenInstanceError):
                    row.tag = 4
                with self.assertRaises(TypeError):
                    row.fields[0] = 4
                self.assertEqual(len(arena), 3)
                self.assertGreater(arena.memory_usage().row_bytes, 0)
                arena.close()
                self.assertEqual(row.fields, (0, 1, 0))

    def test_lift_substitute_and_fuel(self):
        for compact in (False, True):
            with self.subTest(compact=compact), Terms(100, compact=compact) as arena:
                variable = arena.variable(0)
                x = arena.opaque(42)
                app = arena.application(variable, x)
                shifted = arena.lift(app, amount=2, fuel=20)
                self.assertEqual(arena[arena[shifted.term].fields[0]].fields[0], 2)
                self.assertLess(shifted.remaining_fuel, 20)
                replacement = arena.substitute(app, replacement=x, fuel=20)
                self.assertEqual(arena[replacement.term].fields, (x, x, 0))
                self.assertEqual(arena[app].fields, (variable, x, 0))

    def test_limits(self):
        with Terms(1) as arena:
            arena.variable(0)
            with self.assertRaises(ValueError):
                arena.variable(1)
            self.assertEqual(len(arena), 1)
            with self.assertRaises(ValueError):
                arena.lift(0, amount=1, fuel=0)
            with self.assertRaises(ValueError):
                arena.lift(0, amount=1, fuel=MAX_FUEL + 1)
            with self.assertRaises(ValueError):
                arena.lift(0, amount=1, fuel=10, max_depth=MAX_DEPTH + 1)
        with self.assertRaises(ValueError):
            Terms(0)

    def test_valid_generic_schema(self):
        with Terms(10) as arena:
            child = arena.opaque(42, flags=8)
            node = arena.append(tag=42, fields=(child, 0, 0), shape="composite", edges=1)
            row = arena[node]
            self.assertEqual((row.tag, row.shape, row.edges, row.flags), (42, "composite", 1, 8))
            self.assertEqual(arena.opaque(42, flags=8), 2)

    def test_rejects_bad_input_without_appending(self):
        with Terms(10) as arena:
            with self.assertRaises(TypeError):
                arena.variable(1.5)
            with self.assertRaises(TypeError):
                arena.variable(True)
            with self.assertRaises(ValueError):
                arena.variable(-1)
            with self.assertRaises(ValueError):
                arena.application(0, 0)
            self.assertEqual(len(arena), 0)
            with self.assertRaises(ValueError):
                arena.read(1)

    def test_lifetime_and_no_copy(self):
        with self.assertRaisesRegex(RuntimeError, "example"):
            with Terms(2) as arena:
                saved = arena.opaque(42)
                with self.assertRaises(TypeError):
                    copy.copy(arena)
                raise RuntimeError("example")
        self.assertTrue(arena.closed)
        with self.assertRaises(RuntimeError):
            arena.read(saved)
        with self.assertRaises(RuntimeError):
            arena.variable(0)
        arena.close()

    def test_independent_instances(self):
        with Terms(1) as a, Terms(1) as b:
            self.assertEqual(a.opaque(42), 0)
            self.assertEqual(b.opaque(7), 0)
            self.assertEqual(a[0].fields[0], 42)
            self.assertEqual(b[0].fields[0], 7)


if __name__ == "__main__":
    unittest.main()
