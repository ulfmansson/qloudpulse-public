# frozen_string_literal: true

require "date"
require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      # A report's rows for a window, oldest first, then by their dimensions in the order asked, so the same question gets the same answer.
      class Rows
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # The columns the rows are grouped by, as asked.
        attr_accessor :dimensions

        # The window's start, as asked.
        attr_accessor :from

        # How long each row's bucket is. More values may be added in /v1: treat one you do not know as the grain you asked for.
        attr_accessor :grain

        # What each row holds, in the report's order.
        attr_accessor :measures

        # The report's id.
        attr_accessor :report

        # The rows. A row with no value for a measure leaves it out.
        attr_accessor :rows

        # The window's end, as asked.
        attr_accessor :to

        # True when the window held more rows than `limit`: this is not all of it.
        attr_accessor :truncated

        # Instantiates a new Rows and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a rows
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          Rows.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "dimensions" => ->(n) { @dimensions = n.get_collection_of_primitive_values(String) },
            "from" => ->(n) { @from = n.get_date_time_value },
            "grain" => ->(n) { @grain = n.get_string_value },
            "measures" => ->(n) { @measures = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::Measure.create_from_discriminator_value(pn) }) },
            "report" => ->(n) { @report = n.get_string_value },
            "rows" => ->(n) { @rows = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::RowsRows.create_from_discriminator_value(pn) }) },
            "to" => ->(n) { @to = n.get_date_time_value },
            "truncated" => ->(n) { @truncated = n.get_boolean_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_collection_of_primitive_values("dimensions", @dimensions)
          writer.write_date_time_value("from", @from)
          writer.write_string_value("grain", @grain)
          writer.write_collection_of_object_values("measures", @measures)
          writer.write_string_value("report", @report)
          writer.write_collection_of_object_values("rows", @rows)
          writer.write_date_time_value("to", @to)
          writer.write_boolean_value("truncated", @truncated)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
