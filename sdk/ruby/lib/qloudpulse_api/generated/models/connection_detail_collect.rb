# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      # The setup of the `qloudpulse-collect` source that feeds the account, where one does.
      class ConnectionDetailCollect
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # Its figures are ready.
        attr_accessor :done

        # Whether its client reported any step. False where it reports none, so its first three steps stay blank whatever happened.
        attr_accessor :reported

        # The source's `source_id`.
        attr_accessor :source_id

        # The steps property
        attr_accessor :steps

        # Instantiates a new ConnectionDetailCollect and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a connection_detail_collect
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          ConnectionDetailCollect.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "done" => ->(n) { @done = n.get_boolean_value },
            "reported" => ->(n) { @reported = n.get_boolean_value },
            "sourceId" => ->(n) { @source_id = n.get_string_value },
            "steps" => ->(n) { @steps = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::ConnectionStep.create_from_discriminator_value(pn) }) }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_boolean_value("done", @done)
          writer.write_boolean_value("reported", @reported)
          writer.write_string_value("sourceId", @source_id)
          writer.write_collection_of_object_values("steps", @steps)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
