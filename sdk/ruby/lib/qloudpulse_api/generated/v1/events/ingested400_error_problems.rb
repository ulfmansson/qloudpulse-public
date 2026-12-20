# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module V1
      module Events
        class Ingested400ErrorProblems
          include MicrosoftKiotaAbstractions::Parsable
          include MicrosoftKiotaAbstractions::AdditionalDataHolder

          # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
          attr_accessor :additional_data

          # The index property
          attr_accessor :index

          # The reasons property
          attr_accessor :reasons

          # Instantiates a new Ingested400ErrorProblems and sets the default values.
          # @return a void
          def initialize
            @additional_data = {}
          end

          # Creates a new instance of the appropriate class based on discriminator value
          # @param parse_node The parse node to use to read the discriminator value and create the object
          # @return a ingested400_error_problems
          def self.create_from_discriminator_value(parse_node)
            raise StandardError, "parse_node cannot be null" if parse_node.nil?

            Ingested400ErrorProblems.new
          end

          # The deserialization information for the current model
          # @return a i_dictionary
          def get_field_deserializers
            {
              "index" => ->(n) { @index = n.get_number_value },
              "reasons" => ->(n) { @reasons = n.get_collection_of_primitive_values(String) }
            }
          end

          # Serializes information the current object
          # @param writer Serialization writer to use to serialize this model
          # @return a void
          def serialize(writer)
            raise StandardError, "writer cannot be null" if writer.nil?

            writer.write_number_value("index", @index)
            writer.write_collection_of_primitive_values("reasons", @reasons)
            writer.write_additional_data(@additional_data)
          end
        end
      end
    end
  end
end
