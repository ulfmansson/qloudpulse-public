# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class AllocationStatementClouds
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # As its bill names it, as in `GET /v1/costs`: `AWS`, `Microsoft`.
        attr_accessor :provider

        # Where its own bill of the month stands. More values may be added in /v1: treat one you do not know as `preliminary`.
        attr_accessor :state

        # Whether any of its cost carries a value of the key. False when its bill has no tags: then all of its cost is untagged.
        attr_accessor :tagged

        # Its untagged cost no shared cost took. A decimal string, never rounded. Null for a partial key.
        attr_accessor :untagged

        # Instantiates a new AllocationStatementClouds and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a allocation_statement_clouds
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          AllocationStatementClouds.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "provider" => ->(n) { @provider = n.get_string_value },
            "state" => ->(n) { @state = n.get_string_value },
            "tagged" => ->(n) { @tagged = n.get_boolean_value },
            "untagged" => ->(n) { @untagged = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_string_value("provider", @provider)
          writer.write_string_value("state", @state)
          writer.write_boolean_value("tagged", @tagged)
          writer.write_string_value("untagged", @untagged)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
