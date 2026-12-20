# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      # The priced attributes after the change; null for a delete. One neither side's inputs set comes from the old state's outputs; for a resource left the same, from its outputs where its inputs leave one out.
      class EstimateResourceChangeAfter
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # Instantiates a new EstimateResourceChangeAfter and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a estimate_resource_change_after
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          EstimateResourceChangeAfter.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {}
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
