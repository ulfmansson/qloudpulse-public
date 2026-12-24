# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class AllocationStatementLines
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # A decimal string, never rounded.
        attr_accessor :direct

        # Its share of each shared cost, by the shared cost's id: only those that gave it one.
        attr_accessor :shares

        # A decimal string, never rounded.
        attr_accessor :total

        # The value property
        attr_accessor :value

        # Instantiates a new AllocationStatementLines and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a allocation_statement_lines
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          AllocationStatementLines.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "direct" => ->(n) { @direct = n.get_string_value },
            "shares" => ->(n) { @shares = n.get_object_value(->(pn) { QloudpulseApi::Generated::Models::AllocationStatementLinesShares.create_from_discriminator_value(pn) }) },
            "total" => ->(n) { @total = n.get_string_value },
            "value" => ->(n) { @value = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_string_value("direct", @direct)
          writer.write_object_value("shares", @shares)
          writer.write_string_value("total", @total)
          writer.write_string_value("value", @value)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
