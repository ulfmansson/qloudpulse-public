# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      # The qloudpulse-stack releases this install expects. An older client than latest says a newer one is out; the endpoint refuses one below minimum.
      class EstimateCatalogueClient
        include MicrosoftKiotaAbstractions::Parsable

        # The download property
        attr_accessor :download

        # The latest property
        attr_accessor :latest

        # The minimum property
        attr_accessor :minimum

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a estimate_catalogue_client
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          EstimateCatalogueClient.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "download" => ->(n) { @download = n.get_string_value },
            "latest" => ->(n) { @latest = n.get_string_value },
            "minimum" => ->(n) { @minimum = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_string_value("download", @download)
          writer.write_string_value("latest", @latest)
          writer.write_string_value("minimum", @minimum)
        end
      end
    end
  end
end
