# frozen_string_literal: true

require "packed_arena"

def check(expected, actual)
  raise "expected #{expected.inspect}, got #{actual.inspect}" unless expected == actual
end

specification = Gem.loaded_specs.fetch("packed_arena")
check(ENV.fetch("EXPECTED_VERSION"), PackedArena::VERSION)
check(ENV.fetch("EXPECTED_VERSION"), specification.version.to_s)
check(ENV["EXPECTED_PLATFORM"], specification.platform.to_s) if ENV["EXPECTED_PLATFORM"]
check(false, specification.full_gem_path.start_with?(File.expand_path("../../..", __dir__)))

PackedArena::Terms.open(max_terms: 100_000) do |arena|
  domain = arena.opaque(7)
  bound = arena.variable(0)
  body = arena.application(bound, domain)
  term = arena.lambda(domain, body)
  check(:lambda, arena[term].kind)
  check(0, arena[term].free_depth)

  shifted = arena.lift(arena.variable(1), amount: 2, fuel: 100)
  check(3, arena[shifted.term].left)
  check(99, shifted.remaining_fuel)

  replaced = arena.substitute(body, replacement: domain, fuel: 100)
  check([domain, domain, 0], arena[replaced.term].fields)
  check([bound, domain, 0], arena[body].fields)
end

PackedArena::FloatRows.open(columns: 2, max_rows: 100) do |rows|
  first = rows.add(1.2, 3.4)
  second = rows.add(2.1, 4.2)
  check([4.5, 11.0], rows.sum(first, second, first))
  check([1.2, 3.4], rows[first])
  check([4.5, 11.0], rows.weighted_sum(ids: [first, second], weights: [2.0, 1.0]))
  check([1.2, 2.1], rows.dot_products([1.0, 0.0], ids: [first, second]))
end

puts "packed_arena #{specification.full_name} passed on #{RUBY_DESCRIPTION}"
