# frozen_string_literal: true

require "date"
require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class ConnectionStep
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # When it happened. Null while it has not, or where nothing records when.
        attr_accessor :at

        # The done property
        attr_accessor :done

        # For the connection: `connected`, `credential_checked` (not for a cluster) and `first_figure` (AWS and clusters). For a collect source: `connected`, `role_works`, `bundle_sent`, `bundle_received`, `bundle_read`, `figures_ready`.
        attr_accessor :name

        # Instantiates a new ConnectionStep and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a connection_step
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          ConnectionStep.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "at" => ->(n) { @at = n.get_date_time_value },
            "done" => ->(n) { @done = n.get_boolean_value },
            "name" => ->(n) { @name = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_date_time_value("at", @at)
          writer.write_boolean_value("done", @done)
          writer.write_string_value("name", @name)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
