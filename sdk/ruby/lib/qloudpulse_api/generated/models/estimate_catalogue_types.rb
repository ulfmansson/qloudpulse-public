# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class EstimateCatalogueTypes
        include MicrosoftKiotaAbstractions::Parsable

        # The paths that set its price, up to four steps: a.b takes b from the object a, or from every object in the list a.
        attr_accessor :attributes

        # What the comment calls it.
        attr_accessor :label

        # Attributes whose value is another resource, sent as that resource's key under references.
        attr_accessor :references

        # The type property
        attr_accessor :type

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a estimate_catalogue_types
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          EstimateCatalogueTypes.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "attributes" => ->(n) { @attributes = n.get_collection_of_primitive_values(String) },
            "label" => ->(n) { @label = n.get_string_value },
            "references" => ->(n) { @references = n.get_collection_of_primitive_values(String) },
            "type" => ->(n) { @type = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_collection_of_primitive_values("attributes", @attributes)
          writer.write_string_value("label", @label)
          writer.write_collection_of_primitive_values("references", @references)
          writer.write_string_value("type", @type)
        end
      end
    end
  end
end
