# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      # POST /api/report/public/estimates/catalogue: the resource types the client found in a preview or a plan, type names only. Open without a token.
      class EstimateCatalogueQuestion
        include MicrosoftKiotaAbstractions::Parsable

        # What the types were read from; pulumi when left out. With terraform or opentofu the types are a plan's, such as aws_db_instance, and the answer is in a plan's names: each type, and its attributes and references in snake_case.
        attr_accessor :tool

        # The types property
        attr_accessor :types

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a estimate_catalogue_question
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          EstimateCatalogueQuestion.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "tool" => ->(n) { @tool = n.get_enum_value(QloudpulseApi::Generated::Models::EstimateCatalogueQuestionTool) },
            "types" => ->(n) { @types = n.get_collection_of_primitive_values(String) }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_enum_value("tool", @tool)
          writer.write_collection_of_primitive_values("types", @types)
        end
      end
    end
  end
end
