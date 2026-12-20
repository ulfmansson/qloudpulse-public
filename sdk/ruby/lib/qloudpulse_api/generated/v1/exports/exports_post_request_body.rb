# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module V1
      module Exports
        class ExportsPostRequestBody
          include MicrosoftKiotaAbstractions::Parsable
          include MicrosoftKiotaAbstractions::AdditionalDataHolder

          # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
          attr_accessor :additional_data

          # The first month, such as 2026-01.
          attr_accessor :from

          # `focus`: the bill as FOCUS 1.0. `everything`: all of it, as a zip.
          attr_accessor :kind

          # The last month, whole: this month at the latest, at most 12 after from.
          attr_accessor :to

          # Instantiates a new ExportsPostRequestBody and sets the default values.
          # @return a void
          def initialize
            @additional_data = {}
          end

          # Creates a new instance of the appropriate class based on discriminator value
          # @param parse_node The parse node to use to read the discriminator value and create the object
          # @return a exports_post_request_body
          def self.create_from_discriminator_value(parse_node)
            raise StandardError, "parse_node cannot be null" if parse_node.nil?

            ExportsPostRequestBody.new
          end

          # The deserialization information for the current model
          # @return a i_dictionary
          def get_field_deserializers
            {
              "from" => ->(n) { @from = n.get_string_value },
              "kind" => ->(n) { @kind = n.get_enum_value(QloudpulseApi::Generated::V1::Exports::ExportsPostRequestBodyKind) },
              "to" => ->(n) { @to = n.get_string_value }
            }
          end

          # Serializes information the current object
          # @param writer Serialization writer to use to serialize this model
          # @return a void
          def serialize(writer)
            raise StandardError, "writer cannot be null" if writer.nil?

            writer.write_string_value("from", @from)
            writer.write_enum_value("kind", @kind)
            writer.write_string_value("to", @to)
            writer.write_additional_data(@additional_data)
          end
        end
      end
    end
  end
end
