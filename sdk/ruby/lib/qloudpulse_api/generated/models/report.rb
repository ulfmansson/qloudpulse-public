# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      # A report your company can read: what its rows can be grouped by, and what they hold.
      class Report
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # What its rows can be grouped by (`groupBy`) and filtered on (`filter`, `exclude`). Columns follow the report's definition and may change with it.
        attr_accessor :dimensions

        # The heading the app lists it under.
        attr_accessor :group

        # Its id, for `GET /v1/reports/{report}`. Ids follow the app's reports, which are published as qloudpulse adds and improves them: one may be renamed or removed, so read the list rather than keep ids.
        attr_accessor :id

        # What its rows hold, each with its unit. Columns follow the report's definition and may change with it.
        attr_accessor :measures

        # True while its figures may still change, such as before the bill holds the day.
        attr_accessor :provisional

        # What it shows, in a sentence.
        attr_accessor :summary

        # Its name in the app.
        attr_accessor :title

        # Instantiates a new Report and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a report
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          Report.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "dimensions" => ->(n) { @dimensions = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::ReportDimensions.create_from_discriminator_value(pn) }) },
            "group" => ->(n) { @group = n.get_string_value },
            "id" => ->(n) { @id = n.get_string_value },
            "measures" => ->(n) { @measures = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::Measure.create_from_discriminator_value(pn) }) },
            "provisional" => ->(n) { @provisional = n.get_boolean_value },
            "summary" => ->(n) { @summary = n.get_string_value },
            "title" => ->(n) { @title = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_collection_of_object_values("dimensions", @dimensions)
          writer.write_string_value("group", @group)
          writer.write_string_value("id", @id)
          writer.write_collection_of_object_values("measures", @measures)
          writer.write_boolean_value("provisional", @provisional)
          writer.write_string_value("summary", @summary)
          writer.write_string_value("title", @title)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
