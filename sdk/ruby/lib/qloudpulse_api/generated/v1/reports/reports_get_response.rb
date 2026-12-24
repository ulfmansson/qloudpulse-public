# frozen_string_literal: true

require "microsoft_kiota_abstractions"
require_relative "../../models/models"

module QloudpulseApi
  module Generated
    module V1
      module Reports
        class ReportsGetResponse
          include MicrosoftKiotaAbstractions::Parsable
          include MicrosoftKiotaAbstractions::AdditionalDataHolder

          # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
          attr_accessor :additional_data

          # The reports property
          attr_accessor :reports

          # Instantiates a new ReportsGetResponse and sets the default values.
          # @return a void
          def initialize
            @additional_data = {}
          end

          # Creates a new instance of the appropriate class based on discriminator value
          # @param parse_node The parse node to use to read the discriminator value and create the object
          # @return a reports_get_response
          def self.create_from_discriminator_value(parse_node)
            raise StandardError, "parse_node cannot be null" if parse_node.nil?

            ReportsGetResponse.new
          end

          # The deserialization information for the current model
          # @return a i_dictionary
          def get_field_deserializers
            {
              "reports" => ->(n) { @reports = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::Report.create_from_discriminator_value(pn) }) }
            }
          end

          # Serializes information the current object
          # @param writer Serialization writer to use to serialize this model
          # @return a void
          def serialize(writer)
            raise StandardError, "writer cannot be null" if writer.nil?

            writer.write_collection_of_object_values("reports", @reports)
            writer.write_additional_data(@additional_data)
          end
        end
      end
    end
  end
end
