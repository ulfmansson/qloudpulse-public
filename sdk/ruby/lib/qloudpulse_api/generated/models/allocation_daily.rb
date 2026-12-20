# frozen_string_literal: true

require "date"
require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class AllocationDaily
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # What every amount is in, as ISO 4217.
        attr_accessor :currency

        # Each day the report holds in the window, oldest first.
        attr_accessor :days

        # The first day, as asked.
        attr_accessor :from

        # The tag key read: the one asked for, or the default.
        attr_accessor :key

        # The day after the last, as asked.
        attr_accessor :to

        # The value read, as asked; `(untagged)` for the cost without one.
        attr_accessor :value

        # Instantiates a new AllocationDaily and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a allocation_daily
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          AllocationDaily.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "currency" => ->(n) { @currency = n.get_string_value },
            "days" => ->(n) { @days = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::AllocationDailyDays.create_from_discriminator_value(pn) }) },
            "from" => ->(n) { @from = n.get_date_value },
            "key" => ->(n) { @key = n.get_string_value },
            "to" => ->(n) { @to = n.get_date_value },
            "value" => ->(n) { @value = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_string_value("currency", @currency)
          writer.write_collection_of_object_values("days", @days)
          writer.write_date_value("from", @from)
          writer.write_string_value("key", @key)
          writer.write_date_value("to", @to)
          writer.write_string_value("value", @value)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
