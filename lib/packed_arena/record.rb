# frozen_string_literal: true

module PackedArena
  module Record
    def self.define(*members, &body)
      return Data.define(*members, &body) if defined?(Data.define)

      Struct.new(*members, keyword_init: true) do
        members.each { |member| undef_method("#{member}=") }
        undef_method(:[]=)

        define_method(:initialize) do |**fields|
          missing = members - fields.keys
          raise ArgumentError, "missing keywords: #{missing.join(", ")}" unless missing.empty?

          super(**fields)
          freeze
        end

        class_eval(&body) if body
      end
    end
  end
end
