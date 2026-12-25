# frozen_string_literal: true

require_relative "support"
require "packed_arena"
require "objspace"

class FloatRowsTest < PackedArenaTest
  ROW_BYTES = 2 * 8

  def native(rows) = rows.instance_variable_get(:@native)

  def memsize(rows) = ObjectSpace.memsize_of(native(rows))

  def test_spreadsheet_api_and_owned_snapshots
    PackedArena::FloatRows.open(columns: 2, max_rows: 10) do |rows|
      assert rows.empty?
      first = rows.add(1.2, 3.4)
      second = rows.add(2.1, 4.2)
      assert_equal [0, 1], [first, second]
      assert_equal 2, rows.count
      assert_equal 2, rows.columns
      assert_equal [4.5, 11.0], rows.sum(first, second, first)
      assert_equal [1.2, 3.4], rows[first]
      assert_equal [2.1, 4.2, 1.2, 3.4], rows.gather_rows([second, first])
      assert rows[first].frozen?
      assert rows.sum(first).frozen?
      assert rows.gather_rows([first]).frozen?
      assert_raises(FrozenError) { rows[first][0] = 42.0 }
      assert_raises(TypeError) { rows.dup }
    end
  end

  def test_multispan_duplicate_empty_and_compensated_sum
    PackedArena::FloatRows.open(columns: 1, max_rows: 5) do |rows|
      big = rows.append([1e16])
      small = rows.append([1.0])
      neg = rows.append([-1e16])
      assert_equal [1.0], rows.sum(big, small, neg)
      assert_equal [2.0], rows.sum(small, small)
      assert_equal [1e16, 1.0, -1e16], rows.gather_rows([big], 3)
      assert_equal [1e16, 1.0, -1e16], rows.sum_rows([big], 3)
      assert_equal [0.0, 0.0], rows.sum_rows([], 2)
      assert_equal [], rows.gather_rows([])
    end
  end

  def test_weighted_sums_and_selected_dot_products
    PackedArena::FloatRows.open(columns: 2, max_rows: 5) do |rows|
      first = rows.add(1.0, 2.0)
      second = rows.add(3.0, 4.0)
      assert_equal [2.0, 6.0], rows.weighted_sum(ids: [first, second, first], weights: [2.0, -1.0, 3.0])
      assert_equal [0.0, 2.0, 0.0], rows.dot_products([2.0, -1.0], ids: [first, second, first])
      assert_equal [3.0], rows.dot_products([2.0, -1.0, 1.0, 0.0], ids: [first], span: 2)
      assert_equal [0.0, 0.0], rows.weighted_sum(ids: [], weights: [])
      assert_equal [], rows.dot_products([1.0, 2.0], ids: [])
      assert rows.dot_products([1.0, 2.0], ids: [first]).frozen?
      assert_raises(ArgumentError) { rows.weighted_sum(ids: [first], weights: []) }
      assert_raises(TypeError) { rows.weighted_sum(ids: [first], weights: [1]) }
      assert_raises(ArgumentError) { rows.weighted_sum(ids: [first], weights: [Float::NAN]) }
      assert_raises(ArgumentError) { rows.dot_products([1.0], ids: [first]) }
      assert_raises(ArgumentError) { rows.dot_products([Float::INFINITY, 0.0], ids: [first]) }
      assert_raises(TypeError) { rows.dot_products([1, 2.0], ids: [first]) }
      assert_raises(ArgumentError) { rows.dot_products([1.0, 2.0], ids: [99]) }
      assert_equal 2, rows.count
    end
  end

  def test_exact_floats_and_ids
    PackedArena::FloatRows.open(columns: 2, max_rows: 2) do |rows|
      assert_raises(TypeError) { rows.add(1, 2.0) }
      assert_raises(TypeError) { rows.append("1.0") }
      assert_raises(ArgumentError) { rows.add(Float::NAN, 0.0) }
      assert_raises(ArgumentError) { rows.add(0.0, Float::INFINITY) }
      assert_raises(ArgumentError) { rows.add(1.0) }
      assert rows.empty?
      first = rows.add(-0.0, Float::MIN)
      assert_equal [-0.0, Float::MIN].pack("G*"), rows[first].pack("G*")
      assert_raises(TypeError) { rows.read(0.5) }
      assert_raises(TypeError) { rows.sum_rows([0.5]) }
      assert_raises(RangeError) { rows.sum_rows([-1]) }
      assert_raises(ArgumentError) { rows.sum_rows([1]) }
      assert_raises(ArgumentError) { rows.sum_rows([first], 2) }
      assert_raises(ArgumentError) { rows.sum_rows([first], 0) }
      assert_raises(ArgumentError) { rows.sum_rows(Array.new(4_097, first)) }
      assert_equal 1, rows.count
    end
  end

  def test_budgets_and_close
    assert_raises(ArgumentError) { PackedArena::FloatRows.new(columns: 0, max_rows: 1) }
    assert_raises(ArgumentError) { PackedArena::FloatRows.new(columns: 9, max_rows: 1) }
    assert_raises(ArgumentError) { PackedArena::FloatRows.new(columns: 8, max_rows: 100_000_000) }
    rows = PackedArena::FloatRows.new(columns: 1, max_rows: 1)
    first = rows.add(Float::MAX)
    assert_raises(ArgumentError) { rows.add(0.0) }
    assert_raises(ArgumentError) { rows.sum(first, first) }
    assert_equal 1, rows.count
    rows.close
    assert rows.closed?
    rows.close
    assert_raises(IOError) { rows.count }
    assert_raises(IOError) { rows.sum(first) }
    assert_raises(IOError) { rows.add(1.0) }
  end

  def test_block_close_and_native_memory
    captured = nil
    assert_raises(RuntimeError) do
      PackedArena::FloatRows.open(columns: 2, max_rows: 10_000) do |rows|
        captured = rows
        native = rows.instance_variable_get(:@native)
        before = ObjectSpace.memsize_of(native)
        5_000.times { rows.add(1.0, 2.0) }
        assert_operator ObjectSpace.memsize_of(native), :>=, before + 5_000 * 16
        raise "example"
      end
    end
    assert captured.closed?
  end

  def test_frozen_tables_reject_appends_and_still_read
    PackedArena::FloatRows.open(columns: 2, max_rows: 3) do |rows|
      first = rows.add(1.0, 2.0)
      rows.freeze
      assert_raises(FrozenError) { rows.add(3.0, 4.0) }
      assert_raises(FrozenError) { rows.append([3.0, 4.0]) }
      assert_equal 1, rows.count
      assert_equal [1.0, 2.0], rows[first]
      assert_equal [2.0, 4.0], rows.sum(first, first)
    end
  end

  def test_constructor_requires_one_complete_form
    assert_equal 2, PackedArena::FloatRows.new(2, 10).columns
    assert_raises(ArgumentError) { PackedArena::FloatRows.new }
    assert_raises(ArgumentError) { PackedArena::FloatRows.new(2) }
    assert_raises(ArgumentError) { PackedArena::FloatRows.new(columns: 2) }
    assert_raises(ArgumentError) { PackedArena::FloatRows.new(max_rows: 10) }
    assert_raises(ArgumentError) { PackedArena::FloatRows.new(2, 10, columns: nil) }
    assert_raises(ArgumentError) { PackedArena::FloatRows.new(2, max_rows: 10) }
    assert_raises(TypeError) { PackedArena::FloatRows.new(columns: nil, max_rows: 10) }
    assert_raises(TypeError) { PackedArena::FloatRows.new(2.0, 10) }
  end

  def test_closed_tables_report_closed_before_argument_errors
    rows = PackedArena::FloatRows.new(columns: 2, max_rows: 10)
    rows.close
    assert_raises(IOError) { rows.empty? }
    assert_raises(IOError) { rows.add(1) }
    assert_raises(IOError) { rows.append("1.0") }
    assert_raises(IOError) { rows.read(-1) }
    assert_raises(IOError) { rows.read(0.5) }
    assert_raises(IOError) { rows.gather_rows([0], 0) }
    assert_raises(IOError) { rows.sum_rows([0], 0) }
    assert_raises(IOError) { rows.weighted_sum(ids: [0], weights: nil) }
    assert_raises(IOError) { rows.dot_products(nil, ids: [0]) }
  end

  def test_open_requires_a_block_and_tables_cannot_be_cloned
    assert_raises(ArgumentError) { PackedArena::FloatRows.open(columns: 2, max_rows: 10) }
    rows = PackedArena::FloatRows.new(columns: 2, max_rows: 10)
    assert_raises(TypeError) { rows.clone }
    rows.close
  end

  def test_weighted_sums_over_spans_are_frozen_and_reject_overflow
    PackedArena::FloatRows.open(columns: 2, max_rows: 4) do |rows|
      first = rows.add(1.0, 2.0)
      second = rows.add(3.0, 4.0)
      rows.add(5.0, 6.0)
      largest = rows.add(Float::MAX, 0.0)
      weighted = rows.weighted_sum(ids: [first, second], weights: [2.0, -1.0], span: 2)
      assert_equal [-1.0, 0.0, 1.0, 2.0], weighted
      assert weighted.frozen?
      assert_raises(ArgumentError) { rows.weighted_sum(ids: [largest], weights: [2.0]) }
      assert_raises(ArgumentError) { rows.dot_products([2.0, 0.0], ids: [largest]) }
      assert_raises(ArgumentError) { rows.add(-Float::INFINITY, 0.0) }
      assert_equal 4, rows.count
    end
  end

  def test_exact_selection_span_and_id_limits
    PackedArena::FloatRows.open(columns: 1, max_rows: 32) do |rows|
      32.times { rows.add(1.0) }
      assert_equal [4_096.0], rows.sum_rows(Array.new(4_096, 0))
      assert_equal Array.new(32, 128.0), rows.sum_rows(Array.new(128, 0), 32)
      assert_raises(ArgumentError) { rows.sum_rows(Array.new(129, 0), 32) }
      assert_raises(ArgumentError) { rows.sum_rows([0], 33) }
      assert_raises(RangeError) { rows.sum_rows([0], -1) }
      [-1, 2**32, 2**64].each do |id|
        assert_raises(RangeError) { rows.read(id) }
        assert_raises(RangeError) { rows.sum_rows([id]) }
      end
    end
  end

  def test_memsize_reports_row_capacity_and_releases_it_on_close
    rows = PackedArena::FloatRows.new(columns: 2, max_rows: 10_000)
    empty = memsize(rows)
    rows.add(1.0, 2.0)
    assert_equal empty + 4_096 * ROW_BYTES, memsize(rows)
    4_096.times { rows.add(1.0, 2.0) }
    assert_equal empty + 8_192 * ROW_BYTES, memsize(rows)
    2.times do
      rows.close
      assert_equal empty, memsize(rows)
    end
  end

  def test_growth_and_close_adjust_ruby_memory_pressure
    GC.start
    GC.disable
    rows = PackedArena::FloatRows.new(columns: 2, max_rows: 200_000)
    values = [1.0, 2.0].freeze
    before = GC.stat(:malloc_increase_bytes)
    150_000.times { rows.append(values) }
    grown = GC.stat(:malloc_increase_bytes)
    assert_operator grown - before, :>=, 150_000 * ROW_BYTES
    rows.close
    assert_operator grown - GC.stat(:malloc_increase_bytes), :>=, 150_000 * ROW_BYTES / 2
  ensure
    GC.enable
  end

  def test_collects_unclosed_tables
    klass = PackedArena.const_get(:NativeFloatRows)
    GC.start
    baseline = ObjectSpace.each_object(klass).count
    200.times { PackedArena::FloatRows.new(columns: 1, max_rows: 10).add(1.0) }
    3.times { GC.start }
    assert_operator ObjectSpace.each_object(klass).count, :<, baseline + 100
  end

  def test_survives_stress_collection_during_growth_reads_and_close
    GC.stress = true
    10.times do
      rows = PackedArena::FloatRows.new(columns: 2, max_rows: 10)
      first = rows.add(1.0, 2.0)
      second = rows.add(3.0, 4.0)
      assert_equal [1.0, 2.0, 3.0, 4.0], rows.gather_rows([first, second])
      assert_equal [4.0, 6.0], rows.sum(first, second)
      assert_equal [5.0, 8.0], rows.weighted_sum(ids: [first, second], weights: [2.0, 1.0])
      assert_equal [3.0, 7.0], rows.dot_products([1.0, 1.0], ids: [first, second])
      assert_raises(ArgumentError) { rows.read(99) }
      rows.close
    end
  ensure
    GC.stress = false
  end
end

FloatRowsTest.run!
