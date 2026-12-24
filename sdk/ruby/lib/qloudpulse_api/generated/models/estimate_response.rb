# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class EstimateResponse
        include MicrosoftKiotaAbstractions::Parsable

        # Names this estimate, so the change event sent after apply can refer to it. Only in an answer that was kept.
        attr_accessor :estimate_id

        # One answer per resource sent, those left the same included (an endpoint from before 2026-11-19 left them out).
        attr_accessor :resources

        # Whether the endpoint kept the estimate (docs/adr/0140). false when the request said store: false or the company keeps nothing for every run: the answer then has no estimateId and no url, and nothing of the request was written. Left out by an endpoint from before 2026-11-21, which kept every estimate.
        attr_accessor :stored

        # The estimate's page in the reports (docs/adr/0133). Only in an answer that was kept. The page names the resources from what was kept; a client from before 2026-11-21, which sent no names, added #names=<base64url of a JSON object of key to name>, which the page still reads.
        attr_accessor :url

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a estimate_response
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          EstimateResponse.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "estimateId" => ->(n) { @estimate_id = n.get_string_value },
            "resources" => ->(n) { @resources = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::EstimateResourceEstimate.create_from_discriminator_value(pn) }) },
            "stored" => ->(n) { @stored = n.get_boolean_value },
            "url" => ->(n) { @url = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_string_value("estimateId", @estimate_id)
          writer.write_collection_of_object_values("resources", @resources)
          writer.write_boolean_value("stored", @stored)
          writer.write_string_value("url", @url)
        end
      end
    end
  end
end
