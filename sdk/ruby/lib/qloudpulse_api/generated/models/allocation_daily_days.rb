# frozen_string_literal: true

require "date"
require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class AllocationDailyDays
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # Whether the day's figures can still change: `final` once AWS has finalized the bill, `estimated` before, `run-rate` for days the bill does not hold yet. Null where the report does not say. More values may be added in /v1.
        attr_accessor :bill_status

        # The day property
        attr_accessor :day

        # The value's own cost that day that no shared cost took. A decimal string, never rounded.
        attr_accessor :direct

        # Its share of the key's shared costs that day. A decimal string, never rounded.
        attr_accessor :shared

        # A decimal string, never rounded.
        attr_accessor :total

        # Instantiates a new AllocationDailyDays and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a allocation_daily_days
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          AllocationDailyDays.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "billStatus" => ->(n) { @bill_status = n.get_string_value },
            "day" => ->(n) { @day = n.get_date_value },
            "direct" => ->(n) { @direct = n.get_string_value },
            "shared" => ->(n) { @shared = n.get_string_value },
            "total" => ->(n) { @total = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_string_value("billStatus", @bill_status)
          writer.write_date_value("day", @day)
          writer.write_string_value("direct", @direct)
          writer.write_string_value("shared", @shared)
          writer.write_string_value("total", @total)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
