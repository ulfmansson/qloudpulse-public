# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class AllocationStatementSharedCosts
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # Everything it picked in the month.
        attr_accessor :amount

        # The id property
        attr_accessor :id

        # The name property
        attr_accessor :name

        # What was not split because there was no one to give it to: all of it, or nothing.
        attr_accessor :not_split

        # How it is divided. More values may be added in /v1.
        attr_accessor :split

        # Instantiates a new AllocationStatementSharedCosts and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a allocation_statement_shared_costs
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          AllocationStatementSharedCosts.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "amount" => ->(n) { @amount = n.get_string_value },
            "id" => ->(n) { @id = n.get_guid_value },
            "name" => ->(n) { @name = n.get_string_value },
            "notSplit" => ->(n) { @not_split = n.get_string_value },
            "split" => ->(n) { @split = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_string_value("amount", @amount)
          writer.write_guid_value("id", @id)
          writer.write_string_value("name", @name)
          writer.write_string_value("notSplit", @not_split)
          writer.write_string_value("split", @split)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
