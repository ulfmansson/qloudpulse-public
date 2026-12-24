# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      # What `POST /v1/events` answers: how many events were taken, and for a 400 each refused event's place in `events` (0 for a single event) and why. A batch is taken whole or not at all.
      class Ingested
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # On a 400, one entry per refused event.
        attr_accessor :problems

        # How many events were taken: 0 on a 400.
        attr_accessor :taken

        # `Taken`, or `Refused: nothing was taken`.
        attr_accessor :title

        # Instantiates a new Ingested and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a ingested
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          Ingested.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "problems" => ->(n) { @problems = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::IngestedProblems.create_from_discriminator_value(pn) }) },
            "taken" => ->(n) { @taken = n.get_number_value },
            "title" => ->(n) { @title = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_collection_of_object_values("problems", @problems)
          writer.write_number_value("taken", @taken)
          writer.write_string_value("title", @title)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
