# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class AllocationStatementNotCounted
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # What the bill is in, as ISO 4217.
        attr_accessor :currency

        # As its bill names it.
        attr_accessor :provider

        # Instantiates a new AllocationStatementNotCounted and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a allocation_statement_not_counted
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          AllocationStatementNotCounted.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "currency" => ->(n) { @currency = n.get_string_value },
            "provider" => ->(n) { @provider = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_string_value("currency", @currency)
          writer.write_string_value("provider", @provider)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
