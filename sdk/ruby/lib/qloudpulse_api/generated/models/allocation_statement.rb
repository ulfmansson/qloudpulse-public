# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class AllocationStatement
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # Only with `cloud`. The clouds with cost in the month; for a partial key, those its values have cost of their own on. Their `untagged` adds up to the statement's.
        attr_accessor :clouds

        # What every amount is in, as ISO 4217.
        attr_accessor :currency

        # The tag key read: the one asked for, or the default. Null when your bill holds no tag key yet.
        attr_accessor :key

        # The tag keys a statement can be read for.
        attr_accessor :keys

        # One per value with direct cost or a share, the largest total first.
        attr_accessor :lines

        # The month, as `2026-11`.
        attr_accessor :month

        # The months a statement can be read for, newest first.
        attr_accessor :months

        # Only with `cloud`. Clouds with cost in the month that is in no figure, since their bill gives no amount for it in `currency`. Empty for a partial key.
        attr_accessor :not_counted

        # Whether the report holds any cost in the month.
        attr_accessor :observed

        # Whether your key reads only its group's values. Then `tagged`, `untagged` and `shared` are null, and each shared cost has only its id and name.
        attr_accessor :partial

        # This month: its cost runs to the month's end on the run rate.
        attr_accessor :projected

        # What the shared costs took in all.
        attr_accessor :shared

        # The key's shared costs, in the order they pick rows.
        attr_accessor :shared_costs

        # Where the month's bill stands (docs/adr/0120). More values may be added in /v1: treat one you do not know as `preliminary`.
        attr_accessor :state

        # The cost whose rows carried a value of the key, whether or not a shared cost took it.
        attr_accessor :tagged

        # What the month cost, or for a partial key its lines' total. A decimal string, never rounded.
        attr_accessor :total

        # The untagged cost no shared cost took.
        attr_accessor :untagged

        # Instantiates a new AllocationStatement and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a allocation_statement
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          AllocationStatement.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "clouds" => ->(n) { @clouds = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::AllocationStatementClouds.create_from_discriminator_value(pn) }) },
            "currency" => ->(n) { @currency = n.get_string_value },
            "key" => ->(n) { @key = n.get_string_value },
            "keys" => ->(n) { @keys = n.get_collection_of_primitive_values(String) },
            "lines" => ->(n) { @lines = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::AllocationStatementLines.create_from_discriminator_value(pn) }) },
            "month" => ->(n) { @month = n.get_string_value },
            "months" => ->(n) { @months = n.get_collection_of_primitive_values(String) },
            "notCounted" => ->(n) { @not_counted = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::AllocationStatementNotCounted.create_from_discriminator_value(pn) }) },
            "observed" => ->(n) { @observed = n.get_boolean_value },
            "partial" => ->(n) { @partial = n.get_boolean_value },
            "projected" => ->(n) { @projected = n.get_boolean_value },
            "shared" => ->(n) { @shared = n.get_string_value },
            "sharedCosts" => ->(n) { @shared_costs = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::AllocationStatementSharedCosts.create_from_discriminator_value(pn) }) },
            "state" => ->(n) { @state = n.get_string_value },
            "tagged" => ->(n) { @tagged = n.get_string_value },
            "total" => ->(n) { @total = n.get_string_value },
            "untagged" => ->(n) { @untagged = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_collection_of_object_values("clouds", @clouds)
          writer.write_string_value("currency", @currency)
          writer.write_string_value("key", @key)
          writer.write_collection_of_primitive_values("keys", @keys)
          writer.write_collection_of_object_values("lines", @lines)
          writer.write_string_value("month", @month)
          writer.write_collection_of_primitive_values("months", @months)
          writer.write_collection_of_object_values("notCounted", @not_counted)
          writer.write_boolean_value("observed", @observed)
          writer.write_boolean_value("partial", @partial)
          writer.write_boolean_value("projected", @projected)
          writer.write_string_value("shared", @shared)
          writer.write_collection_of_object_values("sharedCosts", @shared_costs)
          writer.write_string_value("state", @state)
          writer.write_string_value("tagged", @tagged)
          writer.write_string_value("total", @total)
          writer.write_string_value("untagged", @untagged)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
