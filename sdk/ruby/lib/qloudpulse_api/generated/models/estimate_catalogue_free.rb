# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class EstimateCatalogueFree
        include MicrosoftKiotaAbstractions::Parsable

        # The reason property
        attr_accessor :reason

        # The type property
        attr_accessor :type

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a estimate_catalogue_free
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          EstimateCatalogueFree.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "reason" => ->(n) { @reason = n.get_string_value },
            "type" => ->(n) { @type = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_string_value("reason", @reason)
          writer.write_string_value("type", @type)
        end
      end
    end
  end
end
