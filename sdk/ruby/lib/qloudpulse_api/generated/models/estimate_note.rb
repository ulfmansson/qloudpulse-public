# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class EstimateNote
        include MicrosoftKiotaAbstractions::Parsable

        # saving: a cheaper choice from the savings catalogue. usage: what an existing resource used. info: anything else.
        attr_accessor :kind

        # The monthlySaving property
        attr_accessor :monthly_saving

        # The recommendation type's risk (docs/adr/0116).
        attr_accessor :risk

        # The text property
        attr_accessor :text

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a estimate_note
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          EstimateNote.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "kind" => ->(n) { @kind = n.get_enum_value(QloudpulseApi::Generated::Models::EstimateNoteKind) },
            "monthlySaving" => ->(n) { @monthly_saving = n.get_float_value },
            "risk" => ->(n) { @risk = n.get_enum_value(QloudpulseApi::Generated::Models::EstimateNoteRisk) },
            "text" => ->(n) { @text = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_enum_value("kind", @kind)
          writer.write_float_value("monthlySaving", @monthly_saving)
          writer.write_enum_value("risk", @risk)
          writer.write_string_value("text", @text)
        end
      end
    end
  end
end
