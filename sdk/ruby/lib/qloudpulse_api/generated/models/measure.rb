# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      # A figure a report's rows hold.
      class Measure
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # Its key in each row's `measures`, and its CSV column.
        attr_accessor :column

        # What the app calls it.
        attr_accessor :label

        # A currency code (ISO 4217) for money, else the definition's unit, or null.
        attr_accessor :unit

        # Instantiates a new Measure and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a measure
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          Measure.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "column" => ->(n) { @column = n.get_string_value },
            "label" => ->(n) { @label = n.get_string_value },
            "unit" => ->(n) { @unit = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_string_value("column", @column)
          writer.write_string_value("label", @label)
          writer.write_string_value("unit", @unit)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
