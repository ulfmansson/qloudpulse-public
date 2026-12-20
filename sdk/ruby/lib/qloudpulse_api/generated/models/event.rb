# frozen_string_literal: true

require "date"
require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      # One change, marked on the cost charts. Only `title` is required. Fields the endpoint does not read are dropped.
      class Event
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # When it happened, with its offset, from 30 days back to an hour ahead. Without it, when it arrived.
        attr_accessor :at

        # Where; matched to the source's environment tag.
        attr_accessor :environment

        # What an infrastructure-as-code change touched, up to 1,000 resources, so the change can be followed to the cost it caused (docs/adr/0124). `qloudpulse-stack` writes it; the Events page shows its fields.
        attr_accessor :iac

        # Your own key for the event: one sent again with the same id replaces it, so a retry adds nothing twice.
        attr_accessor :id

        # What changed; matched to the source's service tag.
        attr_accessor :service

        # Your own; a tag with a cost tag's name is matched too.
        attr_accessor :tags

        # What the marker says. Up to 200 characters.
        attr_accessor :title

        # What kind of change. Without it, the source's kind. This list is what the route takes; it may take more in /v1, so a client that reads events back must expect types it does not know.
        attr_accessor :type

        # The marker links to it. https only.
        attr_accessor :url

        # The release, tag or commit.
        attr_accessor :version

        # Instantiates a new Event and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a event
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          Event.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "at" => ->(n) { @at = n.get_date_time_value },
            "environment" => ->(n) { @environment = n.get_string_value },
            "iac" => ->(n) { @iac = n.get_object_value(->(pn) { QloudpulseApi::Generated::Models::EventIac.create_from_discriminator_value(pn) }) },
            "id" => ->(n) { @id = n.get_string_value },
            "service" => ->(n) { @service = n.get_string_value },
            "tags" => ->(n) { @tags = n.get_object_value(->(pn) { QloudpulseApi::Generated::Models::EventTags.create_from_discriminator_value(pn) }) },
            "title" => ->(n) { @title = n.get_string_value },
            "type" => ->(n) { @type = n.get_enum_value(QloudpulseApi::Generated::Models::EventType) },
            "url" => ->(n) { @url = n.get_string_value },
            "version" => ->(n) { @version = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_date_time_value("at", @at)
          writer.write_string_value("environment", @environment)
          writer.write_object_value("iac", @iac)
          writer.write_string_value("id", @id)
          writer.write_string_value("service", @service)
          writer.write_object_value("tags", @tags)
          writer.write_string_value("title", @title)
          writer.write_enum_value("type", @type)
          writer.write_string_value("url", @url)
          writer.write_string_value("version", @version)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
