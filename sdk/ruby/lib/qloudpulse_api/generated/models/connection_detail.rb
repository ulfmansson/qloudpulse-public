# frozen_string_literal: true

require "date"
require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class ConnectionDetail
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # When this was worked out.
        attr_accessor :at

        # The setup of the `qloudpulse-collect` source that feeds the account, where one does.
        attr_accessor :collect

        # Whether a client can stop polling: it is `receiving`, it is `checked`, or its collect source's figures are ready.
        attr_accessor :done

        # As in `/v1/connections`: the start of the newest hour of its data (AWS), or when it last sent (a cluster); null before its first figure.
        attr_accessor :latest

        # The name your company gave it, or the account where it has none.
        attr_accessor :name

        # As in `/v1/connections`.
        attr_accessor :problem

        # As asked.
        attr_accessor :provider

        # As asked.
        attr_accessor :ref

        # `receiving`: its data is arriving. `waiting`: connected, its first data not in yet. `failing`: see `problem`. `checked`: a connection read with a key, whose key passed its latest check; nothing records when its data last arrived. `unknown`: what would tell could not be read just now. A word a later version adds reads as `unknown`.
        attr_accessor :status

        # The connection's own steps, in order. Empty for an account only a collect source feeds.
        attr_accessor :steps

        # Instantiates a new ConnectionDetail and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a connection_detail
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          ConnectionDetail.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "at" => ->(n) { @at = n.get_date_time_value },
            "collect" => ->(n) { @collect = n.get_object_value(->(pn) { QloudpulseApi::Generated::Models::ConnectionDetailCollect.create_from_discriminator_value(pn) }) },
            "done" => ->(n) { @done = n.get_boolean_value },
            "latest" => ->(n) { @latest = n.get_date_time_value },
            "name" => ->(n) { @name = n.get_string_value },
            "problem" => ->(n) { @problem = n.get_string_value },
            "provider" => ->(n) { @provider = n.get_string_value },
            "ref" => ->(n) { @ref = n.get_string_value },
            "status" => ->(n) { @status = n.get_enum_value(QloudpulseApi::Generated::Models::ConnectionDetailStatus) },
            "steps" => ->(n) { @steps = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::ConnectionStep.create_from_discriminator_value(pn) }) }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_date_time_value("at", @at)
          writer.write_object_value("collect", @collect)
          writer.write_boolean_value("done", @done)
          writer.write_date_time_value("latest", @latest)
          writer.write_string_value("name", @name)
          writer.write_string_value("problem", @problem)
          writer.write_string_value("provider", @provider)
          writer.write_string_value("ref", @ref)
          writer.write_enum_value("status", @status)
          writer.write_collection_of_object_values("steps", @steps)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
