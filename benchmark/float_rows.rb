# frozen_string_literal: true

# Run with the installed native gem, or ruby -Ilib benchmark/float_rows.rb.
require "packed_arena"
require "json"
require "objspace"

rng = Random.new(42_424)
columns = 8
row_count = 20_000
query_count = 3_000
selected_count = 16
reference = Array.new(row_count) { Array.new(columns) { rng.rand * 2.0 - 1.0 }.freeze }.freeze
selections = Array.new(query_count) { Array.new(selected_count) { rng.rand(row_count) }.freeze }
weights = Array.new(selected_count) { rng.rand * 2.0 - 1.0 }.freeze
query = Array.new(columns) { rng.rand * 2.0 - 1.0 }.freeze

def timings(queries, implementations)
  samples = Hash.new { |hash, key| hash[key] = [] }
  implementations.each_value { |fn| queries.first(100).each { |ids| fn.call(ids) } }
  5.times do |round|
    implementations.keys.rotate(round).each do |label|
      GC.start
      start = Process.clock_gettime(Process::CLOCK_MONOTONIC)
      queries.each { |ids| implementations.fetch(label).call(ids) }
      samples[label] << (Process.clock_gettime(Process::CLOCK_MONOTONIC) - start)
    end
  end
  samples.transform_values { |values| (values.sort.fetch(2) * 1_000).round(2) }
end

PackedArena::FloatRows.open(columns:, max_rows: row_count) do |rows|
  reference.each_with_index do |values, index|
    raise "unexpected row ID" unless rows.append(values) == index
  end
  implementations = {
    sum: {
      ruby: ->(ids) { selected = reference.values_at(*ids); Array.new(columns) { |col| selected.sum { |row| row[col] } } },
      packed: ->(ids) { rows.sum_rows(ids) }
    },
    weighted_sum: {
      ruby: ->(ids) { selected = reference.values_at(*ids); Array.new(columns) { |col| weights.each_index.sum { |idx| selected[idx][col] * weights[idx] } } },
      packed: ->(ids) { rows.weighted_sum(ids:, weights:) }
    },
    dot_products: {
      ruby: ->(ids) { ids.map { |id| row = reference.fetch(id); query.each_index.sum { |col| row[col] * query[col] } } },
      packed: ->(ids) { rows.dot_products(query, ids:) }
    }
  }
  results = implementations.to_h do |name, ops|
    selections.each do |ids|
      raise "#{name}: mismatched numeric result" unless ops[:ruby].call(ids) == ops[:packed].call(ids)
    end
    [name, timings(selections, ops)]
  end
  native = rows.instance_variable_get(:@native)
  memory = {
    ruby_row_arrays: ObjectSpace.memsize_of(reference) + reference.sum { |row| ObjectSpace.memsize_of(row) },
    packed_rows: ObjectSpace.memsize_of(rows) + ObjectSpace.memsize_of(native)
  }
  puts JSON.pretty_generate(
    ruby: RUBY_DESCRIPTION, packed_arena: PackedArena::VERSION,
    row_count:, columns:, query_count:, selected_count:,
    exact_parity: true, median_milliseconds: results, retained_storage_bytes: memory
  )
end
