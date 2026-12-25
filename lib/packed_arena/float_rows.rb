# frozen_string_literal: true

module PackedArena
  # A bounded append-only spreadsheet of finite Float64 values. Row IDs are
  # local to this table, and reads return immutable detached snapshots.
  class FloatRows
    MAX_COLUMNS = 8
    MAX_SELECTED_ROWS = 4_096
    MAX_SPAN = 32

    attr_reader :columns

    # Prefer the keyword form: FloatRows.new(columns: 2, max_rows: 10_000).
    # A two-argument form is also accepted for symmetry with the native core.
    def initialize(*positional, columns: nil, max_rows: nil)
      if positional.any?
        unless positional.length == 2 && columns.nil? && max_rows.nil?
          raise ArgumentError, "use either columns: and max_rows: or two positional values"
        end
        columns, max_rows = positional
      end
      @columns = integer(columns)
      @native = NativeFloatRows.new(@columns, integer(max_rows))
    end

    def self.open(columns:, max_rows:)
      raise ArgumentError, "a block is required" unless block_given?

      rows = new(columns:, max_rows:)
      begin
        yield rows
      ensure
        rows.close
      end
    end

    def count = @native.count
    alias size count

    def empty? = count.zero?
    def closed? = @native.closed?

    def close
      @native.close
      nil
    end

    # Append a row and return its exact, stable ID.
    def add(*values)
      append(values)
    end

    # Array-taking form for callers that already have a vector.
    def append(values)
      raise TypeError, "expected an Array of Float values" unless values.is_a?(Array)
      @native.append(values)
    end

    def row(id)
      @native.row(integer(id)).freeze
    end
    alias read row
    alias [] row

    # Sum one row for each supplied ID, in order. Duplicate IDs repeat.
    def sum(*ids)
      sum_rows(ids)
    end

    # Flat immutable snapshot: each ID selects span adjacent physical rows.
    def gather_rows(ids, span = 1)
      @native.gather_rows(row_ids(ids), integer(span)).freeze
    end

    # Native compensated column sums for the selected logical records.
    def sum_rows(ids, span = 1)
      @native.sum_rows(row_ids(ids), integer(span)).freeze
    end

    # One finite Float weight per selected row, in the same order.
    def weighted_sum(ids:, weights:, span: 1)
      raise TypeError, "expected an Array of weights" unless weights.is_a?(Array)
      @native.weighted_sum_rows(row_ids(ids), weights, integer(span)).freeze
    end

    # One compensated score per selected row against the finite Float query.
    def dot_products(query, ids:, span: 1)
      raise TypeError, "expected an Array of query values" unless query.is_a?(Array)
      @native.dot_products(row_ids(ids), query, integer(span)).freeze
    end

    def initialize_copy(_other)
      raise TypeError, "arenas cannot be copied"
    end

    private

    def integer(value)
      raise TypeError, "expected an Integer" unless value.is_a?(Integer)
      value
    end

    def row_ids(ids)
      raise TypeError, "expected an Array of row IDs" unless ids.is_a?(Array)
      ids
    end
  end
end
