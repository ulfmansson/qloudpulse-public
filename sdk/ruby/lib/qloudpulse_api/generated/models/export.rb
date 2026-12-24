# frozen_string_literal: true

require "date"
require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      # An export and where it stands: `queued`, then `building`, then `ready` or `failed`. Kept 7 days from when it was asked for.
      class Export
        include MicrosoftKiotaAbstractions::Parsable
        include MicrosoftKiotaAbstractions::AdditionalDataHolder

        # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
        attr_accessor :additional_data

        # When it and its file are deleted, 7 days after it was asked for.
        attr_accessor :expires_at

        # Where to download it, with the same key, once it is ready; a path on this host.
        attr_accessor :file

        # The file's name, once it is ready.
        attr_accessor :file_name

        # When its build ended, ready or failed.
        attr_accessor :finished_at

        # The first month, such as 2026-01.
        attr_accessor :from

        # Its id, for `GET /v1/exports/{id}`.
        attr_accessor :id

        # `focus`: the bill as FOCUS 1.0. `everything`: one zip of all of it. More values may be added in /v1: treat one you do not know as a kind of file you do not read.
        attr_accessor :kind

        # Why it failed.
        attr_accessor :reason

        # When it was asked for.
        attr_accessor :requested_at

        # The file's size in bytes, compressed, once it is ready.
        attr_accessor :size_bytes

        # When its build started.
        attr_accessor :started_at

        # Where it stands. Poll `GET /v1/exports/{id}` until it is `ready` or `failed`. More values may be added in /v1: treat one you do not know as not ready yet, and keep polling until `finishedAt` is set.
        attr_accessor :state

        # The last month, whole.
        attr_accessor :to

        # Instantiates a new Export and sets the default values.
        # @return a void
        def initialize
          @additional_data = {}
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a export
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          Export.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "expiresAt" => ->(n) { @expires_at = n.get_date_time_value },
            "file" => ->(n) { @file = n.get_string_value },
            "fileName" => ->(n) { @file_name = n.get_string_value },
            "finishedAt" => ->(n) { @finished_at = n.get_date_time_value },
            "from" => ->(n) { @from = n.get_string_value },
            "id" => ->(n) { @id = n.get_guid_value },
            "kind" => ->(n) { @kind = n.get_string_value },
            "reason" => ->(n) { @reason = n.get_string_value },
            "requestedAt" => ->(n) { @requested_at = n.get_date_time_value },
            "sizeBytes" => ->(n) { @size_bytes = n.get_number_value },
            "startedAt" => ->(n) { @started_at = n.get_date_time_value },
            "state" => ->(n) { @state = n.get_string_value },
            "to" => ->(n) { @to = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_date_time_value("expiresAt", @expires_at)
          writer.write_string_value("file", @file)
          writer.write_string_value("fileName", @file_name)
          writer.write_date_time_value("finishedAt", @finished_at)
          writer.write_string_value("from", @from)
          writer.write_guid_value("id", @id)
          writer.write_string_value("kind", @kind)
          writer.write_string_value("reason", @reason)
          writer.write_date_time_value("requestedAt", @requested_at)
          writer.write_number_value("sizeBytes", @size_bytes)
          writer.write_date_time_value("startedAt", @started_at)
          writer.write_string_value("state", @state)
          writer.write_string_value("to", @to)
          writer.write_additional_data(@additional_data)
        end
      end
    end
  end
end
