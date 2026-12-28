# frozen_string_literal: true

require "date"
require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class Connection
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # When its credential last passed a check, where there is one.
        attr_accessor :checked_at

        # The start of the newest hour of its data (AWS), or when its agent last sent (a cluster). Null when none yet, or not known for its kind.
        attr_accessor :latest

        # The name your company gave it.
        attr_accessor :name

        # Why it is failing, in a word: `refused` (the role refuses us), `paused`, `stopped` (its data stopped), `silent` (a cluster that never sent), or the connection check's own word. Null unless failing.
        attr_accessor :problem

        # The provider's key: `aws`, `kubernetes`, `azure`, `google`, `digitalocean`, `datadog`, `anthropic` and the rest, as the connection's own page names it.
        attr_accessor :provider

        # What the connection's own page knows it by: an AWS account id, a cluster's name, a connection's id. Its address is `/v1/connections/{provider}/{ref}`.
        attr_accessor :ref

        # When it was connected, where that is kept.
        attr_accessor :since

        # `receiving`: its data is arriving. `waiting`: connected, its first data not in yet. `failing`: see `problem`. `checked`: a connection read with a key, whose key passed its latest check; nothing records when its data last arrived. `unknown`: what would tell could not be read just now. A word a later version adds reads as `unknown`.
        attr_accessor :status

        # Instantiates a new Connection and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a connection
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          Connection.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "checkedAt" => ->(n) { @checked_at = n.get_date_time_value },
            "latest" => ->(n) { @latest = n.get_date_time_value },
            "name" => ->(n) { @name = n.get_string_value },
            "problem" => ->(n) { @problem = n.get_string_value },
            "provider" => ->(n) { @provider = n.get_string_value },
            "ref" => ->(n) { @ref = n.get_string_value },
            "since" => ->(n) { @since = n.get_date_time_value },
            "status" => ->(n) { @status = n.get_enum_value(QloudpulseApi::Generated::Models::ConnectionStatus) }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_date_time_value("checkedAt", @checked_at)
          writer.write_date_time_value("latest", @latest)
          writer.write_string_value("name", @name)
          writer.write_string_value("problem", @problem)
          writer.write_string_value("provider", @provider)
          writer.write_string_value("ref", @ref)
          writer.write_date_time_value("since", @since)
          writer.write_enum_value("status", @status)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
