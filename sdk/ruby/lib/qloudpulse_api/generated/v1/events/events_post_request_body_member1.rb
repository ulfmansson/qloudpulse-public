# frozen_string_literal: true

require "microsoft_kiota_abstractions"
require_relative "../../models/models"

module QloudpulseApi
  module Generated
    module V1
      module Events
        class EventsPostRequestBodyMember1
          include MicrosoftKiotaAbstractions::Parsable
          include MicrosoftKiotaAbstractions::AdditionalDataHolder

          # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
          attr_accessor :additional_data

          # The events property
          attr_accessor :events

          # Instantiates a new EventsPostRequestBodyMember1 and sets the default values.
          # @return a void
          def initialize
            @additional_data = {}
          end

          # Creates a new instance of the appropriate class based on discriminator value
          # @param parse_node The parse node to use to read the discriminator value and create the object
          # @return a events_post_request_body_member1
          def self.create_from_discriminator_value(parse_node)
            raise StandardError, "parse_node cannot be null" if parse_node.nil?

            EventsPostRequestBodyMember1.new
          end

          # The deserialization information for the current model
          # @return a i_dictionary
          def get_field_deserializers
            {
              "events" => ->(n) { @events = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::Event.create_from_discriminator_value(pn) }) }
            }
          end

          # Serializes information the current object
          # @param writer Serialization writer to use to serialize this model
          # @return a void
          def serialize(writer)
            raise StandardError, "writer cannot be null" if writer.nil?

            writer.write_collection_of_object_values("events", @events)
            writer.write_additional_data(@additional_data)
          end
        end
      end
    end
  end
end
