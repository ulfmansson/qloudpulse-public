# frozen_string_literal: true

require "date"
require "microsoft_kiota_abstractions"
require_relative "../../models/models"

module QloudpulseApi
  module Generated
    module V1
      module Connections
        class ConnectionsGetResponse
          include MicrosoftKiotaAbstractions::Parsable
          include MicrosoftKiotaAbstractions::AdditionalDataHolder

          # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
          attr_accessor :additional_data

          # When the statuses were worked out; each is judged against it.
          attr_accessor :at

          # The connections property
          attr_accessor :connections

          # Instantiates a new ConnectionsGetResponse and sets the default values.
          # @return a void
          def initialize
            @additional_data = {}
          end

          # Creates a new instance of the appropriate class based on discriminator value
          # @param parse_node The parse node to use to read the discriminator value and create the object
          # @return a connections_get_response
          def self.create_from_discriminator_value(parse_node)
            raise StandardError, "parse_node cannot be null" if parse_node.nil?

            ConnectionsGetResponse.new
          end

          # The deserialization information for the current model
          # @return a i_dictionary
          def get_field_deserializers
            {
              "at" => ->(n) { @at = n.get_date_time_value },
              "connections" => ->(n) { @connections = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::Connection.create_from_discriminator_value(pn) }) }
            }
          end

          # Serializes information the current object
          # @param writer Serialization writer to use to serialize this model
          # @return a void
          def serialize(writer)
            raise StandardError, "writer cannot be null" if writer.nil?

            writer.write_date_time_value("at", @at)
            writer.write_collection_of_object_values("connections", @connections)
            writer.write_additional_data(@additional_data)
          end
        end
      end
    end
  end
end
