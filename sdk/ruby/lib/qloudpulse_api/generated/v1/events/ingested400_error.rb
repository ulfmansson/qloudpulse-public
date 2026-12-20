# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module V1
      module Events
        class Ingested400Error < MicrosoftKiotaAbstractions::ApiError
          include MicrosoftKiotaAbstractions::Parsable
          include MicrosoftKiotaAbstractions::AdditionalDataHolder

          # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
          attr_accessor :additional_data

          # This case: what was refused and what to change.
          attr_accessor :detail

          # The path that was asked for.
          attr_accessor :instance

          # On a 400, one entry per refused event.
          attr_accessor :problems

          # On `POST /v1/estimates`, each reason the request was refused, on its own.
          attr_accessor :reasons

          # The HTTP status code.
          attr_accessor :status

          # How many events were taken: 0 on a 400.
          attr_accessor :taken

          # What went wrong, short and the same for every case of it.
          attr_accessor :title

          # What kind of refusal it is: a URI from `components.x-problems`, each an anchor on the API reference that says what it means. Tell refusals apart by it, not by `title`. A type keeps its meaning; new ones may be added, so handle one you do not know by its `status`.
          attr_accessor :type

          # Instantiates a new Ingested400Error and sets the default values.
          # @return a void
          def initialize
            super
            @additional_data = {}
          end

          # Creates a new instance of the appropriate class based on discriminator value
          # @param parse_node The parse node to use to read the discriminator value and create the object
          # @return a ingested400_error
          def self.create_from_discriminator_value(parse_node)
            raise StandardError, "parse_node cannot be null" if parse_node.nil?

            Ingested400Error.new
          end

          # The deserialization information for the current model
          # @return a i_dictionary
          def get_field_deserializers
            super.merge(
              "detail" => ->(n) { @detail = n.get_string_value },
              "instance" => ->(n) { @instance = n.get_string_value },
              "problems" => ->(n) { @problems = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::V1::Events::Ingested400ErrorProblems.create_from_discriminator_value(pn) }) },
              "reasons" => ->(n) { @reasons = n.get_collection_of_primitive_values(String) },
              "status" => ->(n) { @status = n.get_number_value },
              "taken" => ->(n) { @taken = n.get_number_value },
              "title" => ->(n) { @title = n.get_string_value },
              "type" => ->(n) { @type = n.get_string_value }
            )
          end

          # Serializes information the current object
          # @param writer Serialization writer to use to serialize this model
          # @return a void
          def serialize(writer)
            raise StandardError, "writer cannot be null" if writer.nil?

            super
            writer.write_string_value("detail", @detail)
            writer.write_string_value("instance", @instance)
            writer.write_collection_of_object_values("problems", @problems)
            writer.write_collection_of_primitive_values("reasons", @reasons)
            writer.write_number_value("status", @status)
            writer.write_number_value("taken", @taken)
            writer.write_string_value("title", @title)
            writer.write_string_value("type", @type)
            writer.write_additional_data(@additional_data)
          end
        end
      end
    end
  end
end
