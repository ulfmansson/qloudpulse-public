# frozen_string_literal: true

require "date"
require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class RowsRows
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # The start of the row's hour, day, week or month.
        attr_accessor :bucket

        # The row's value of each column grouped by.
        attr_accessor :dimensions

        # Each measure as a decimal string; one with no value is left out.
        attr_accessor :measures

        # Instantiates a new RowsRows and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a rows_rows
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          RowsRows.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "bucket" => ->(n) { @bucket = n.get_date_time_value },
            "dimensions" => ->(n) { @dimensions = n.get_object_value(->(pn) { QloudpulseApi::Generated::Models::RowsRowsDimensions.create_from_discriminator_value(pn) }) },
            "measures" => ->(n) { @measures = n.get_object_value(->(pn) { QloudpulseApi::Generated::Models::RowsRowsMeasures.create_from_discriminator_value(pn) }) }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_date_time_value("bucket", @bucket)
          writer.write_object_value("dimensions", @dimensions)
          writer.write_object_value("measures", @measures)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
