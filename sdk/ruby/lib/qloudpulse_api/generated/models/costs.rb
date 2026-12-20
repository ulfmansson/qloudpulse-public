# frozen_string_literal: true

require "date"
require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      # The bill for a window, grouped by FOCUS columns.
      class Costs
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # For each provider with rows in the window, the last day its bill holds within the filters and the key's accounts, whatever the window's end. A day after it has no figures yet.
        attr_accessor :complete

        # The from property
        attr_accessor :from

        # The grain property
        attr_accessor :grain

        # The columns grouped by, once each, without `BillingCurrency`, which every row has.
        attr_accessor :group_by

        # The rows property
        attr_accessor :rows

        # The day after the last.
        attr_accessor :to

        # More rows matched than `limit`: ask for a shorter window, fewer groups or a higher limit.
        attr_accessor :truncated

        # Instantiates a new Costs and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a costs
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          Costs.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "complete" => ->(n) { @complete = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::CostsComplete.create_from_discriminator_value(pn) }) },
            "from" => ->(n) { @from = n.get_date_value },
            "grain" => ->(n) { @grain = n.get_enum_value(QloudpulseApi::Generated::Models::CostsGrain) },
            "groupBy" => ->(n) { @group_by = n.get_collection_of_enum_values(QloudpulseApi::Generated::Models::CostsGroupBy) },
            "rows" => ->(n) { @rows = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::CostRow.create_from_discriminator_value(pn) }) },
            "to" => ->(n) { @to = n.get_date_value },
            "truncated" => ->(n) { @truncated = n.get_boolean_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_collection_of_object_values("complete", @complete)
          writer.write_date_value("from", @from)
          writer.write_enum_value("grain", @grain)
          writer.write_collection_of_enum_values("groupBy", @group_by)
          writer.write_collection_of_object_values("rows", @rows)
          writer.write_date_value("to", @to)
          writer.write_boolean_value("truncated", @truncated)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
