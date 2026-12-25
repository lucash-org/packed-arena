# frozen_string_literal: true

module PackedArena
  # A bounded append-only spreadsheet of finite Float64 values. Row IDs are
  # local to this table, and reads return immutable detached snapshots.
  class FloatRows
    MAX_COLUMNS = 8
    MAX_SELECTED_ROWS = 4_096
    MAX_SPAN = 32
    UNSET = Object.new.freeze
    private_constant :UNSET

    attr_reader :columns

    # Prefer the keyword form: FloatRows.new(columns: 2, max_rows: 10_000).
    # A two-argument form is also accepted for symmetry with the native core.
    def initialize(*positional, columns: UNSET, max_rows: UNSET)
      keywords = [columns, max_rows].reject { |limit| limit.equal?(UNSET) }
      unless [positional.length, keywords.length].sort == [0, 2]
        raise ArgumentError, "use either columns: and max_rows: or two positional values"
      end

      @columns, maximum = [*positional, *keywords].map { |limit| integer(limit) }
      @native = NativeFloatRows.new(@columns, maximum)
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

    def count = native.count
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
      mutable_native.append(array(values, "Float values"))
    end

    def row(id)
      native.row(integer(id)).freeze
    end
    alias read row
    alias [] row

    # Sum one row for each supplied ID, in order. Duplicate IDs repeat.
    def sum(*ids)
      sum_rows(ids)
    end

    # Flat immutable snapshot: each ID selects span adjacent physical rows.
    def gather_rows(ids, span = 1)
      native.gather_rows(array(ids, "row IDs"), integer(span)).freeze
    end

    # Native compensated column sums for the selected logical records.
    def sum_rows(ids, span = 1)
      native.sum_rows(array(ids, "row IDs"), integer(span)).freeze
    end

    # One finite Float weight per selected row, in the same order.
    def weighted_sum(ids:, weights:, span: 1)
      native.weighted_sum_rows(array(ids, "row IDs"), array(weights, "weights"), integer(span)).freeze
    end

    # One compensated score per selected row against the finite Float query.
    def dot_products(query, ids:, span: 1)
      native.dot_products(array(ids, "row IDs"), array(query, "query values"), integer(span)).freeze
    end

    def initialize_copy(_other)
      raise TypeError, "arenas cannot be copied"
    end

    private

    def integer(value)
      raise TypeError, "expected an Integer" unless value.is_a?(Integer)
      value
    end

    def array(values, contents)
      raise TypeError, "expected an Array of #{contents}" unless values.is_a?(Array)
      values
    end

    def native
      raise IOError, "arena is closed" if closed?
      @native
    end

    def mutable_native
      raise FrozenError, "arena is frozen" if frozen?
      native
    end
  end
end
