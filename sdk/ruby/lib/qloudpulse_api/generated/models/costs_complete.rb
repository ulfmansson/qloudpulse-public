# frozen_string_literal: true

require "date"
require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class CostsComplete
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # The provider's catalogue key, as on a row.
        attr_accessor :provider

        # The ProviderName property
        attr_accessor :provider_name

        # The through property
        attr_accessor :through

        # Instantiates a new CostsComplete and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a costs_complete
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          CostsComplete.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "provider" => ->(n) { @provider = n.get_string_value },
            "ProviderName" => ->(n) { @provider_name = n.get_string_value },
            "through" => ->(n) { @through = n.get_date_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_string_value("provider", @provider)
          writer.write_string_value("ProviderName", @provider_name)
          writer.write_date_value("through", @through)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
