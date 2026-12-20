# frozen_string_literal: true

require "microsoft_kiota_abstractions"
require_relative "../../models/models"

module QloudpulseApi
  module Generated
    module V1
      module Events
        # Composed type wrapper for classes Event, EventsPostRequestBodyMember1
        class EventsPostRequestBody
          include MicrosoftKiotaAbstractions::Parsable

          # Composed type representation for type Event
          attr_accessor :event

          # Composed type representation for type EventsPostRequestBodyMember1
          attr_accessor :events_post_request_body_member1

          # Creates a new instance of the appropriate class based on discriminator value
          # @param parse_node The parse node to use to read the discriminator value and create the object
          # @return a events_post_request_body
          def self.create_from_discriminator_value(parse_node)
            raise StandardError, "parse_node cannot be null" if parse_node.nil?

            result = EventsPostRequestBody.new
            result.event = QloudpulseApi::Generated::Models::Event.new
            result.events_post_request_body_member1 = QloudpulseApi::Generated::V1::Events::EventsPostRequestBodyMember1.new
            result
          end

          # The deserialization information for the current model
          # @return a i_dictionary
          def get_field_deserializers
            return MicrosoftKiotaAbstractions::ParseNodeHelper.merge_deserializers_for_intersection_wrapper(@event, @events_post_request_body_member1) if @event || @events_post_request_body_member1

            {}
          end

          # Serializes information the current object
          # @param writer Serialization writer to use to serialize this model
          # @return a void
          def serialize(writer)
            raise StandardError, "writer cannot be null" if writer.nil?

            composed_values = [@event, @events_post_request_body_member1].compact
            writer.write_object_value(nil, *composed_values) unless composed_values.empty?
          end
        end
      end
    end
  end
end
