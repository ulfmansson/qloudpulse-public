# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      # The answer to a catalogueQuestion: of the types asked, those the endpoint prices and the attributes the client sends for each, the providers whose other types are counted as not priced, and the client versions. Also what --catalogue reads from a file.
      class EstimateCatalogue
        include MicrosoftKiotaAbstractions::Parsable

        # The qloudpulse-stack releases this install expects. An older client than latest says a newer one is out; the endpoint refuses one below minimum.
        attr_accessor :client

        # The description property
        attr_accessor :description

        # Of the types asked, those AWS charges nothing for of their own, with why, from AWS's pricing pages. The client counts them as no cost: not sent, and not under notPriced.
        attr_accessor :free

        # Pulumi packages, such as aws, whose types outside the list are counted under notPriced. For a plan, the provider's type, the last part of its address: aws for registry.terraform.io/hashicorp/aws.
        attr_accessor :providers

        # The types property
        attr_accessor :types

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a estimate_catalogue
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          EstimateCatalogue.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "client" => ->(n) { @client = n.get_object_value(->(pn) { QloudpulseApi::Generated::Models::EstimateCatalogueClient.create_from_discriminator_value(pn) }) },
            "description" => ->(n) { @description = n.get_string_value },
            "free" => ->(n) { @free = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::EstimateCatalogueFree.create_from_discriminator_value(pn) }) },
            "providers" => ->(n) { @providers = n.get_collection_of_primitive_values(String) },
            "types" => ->(n) { @types = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::EstimateCatalogueTypes.create_from_discriminator_value(pn) }) }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_object_value("client", @client)
          writer.write_string_value("description", @description)
          writer.write_collection_of_object_values("free", @free)
          writer.write_collection_of_primitive_values("providers", @providers)
          writer.write_collection_of_object_values("types", @types)
        end
      end
    end
  end
end
