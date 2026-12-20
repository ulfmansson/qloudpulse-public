# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class EstimateResourceEstimate
        include MicrosoftKiotaAbstractions::Parsable

        # For a share of other resources' cost, such as an ECS service's share of the Auto Scaling groups it runs on: their keys, or inventory:<region>/<capacity provider> for a group another stack holds, found in the company's AWS inventory. Those resources' own figures hold the cost already, so a total leaves this one out. Sent only when the request's features include allocations.
        attr_accessor :allocated_from

        # What the figures come from: the rate the company's bill shows it pays, AWS's list price, or nothing.
        attr_accessor :basis

        # The key property
        attr_accessor :key

        # For an allocated figure, how the cost was divided.
        attr_accessor :method

        # The monthlyAfter property
        attr_accessor :monthly_after

        # The monthlyBefore property
        attr_accessor :monthly_before

        # The notes property
        attr_accessor :notes

        # For a resource that costs nothing of its own, such as a task definition, launch template or capacity provider: the keys of the priced resources whose figures hold its cost.
        attr_accessor :priced_with

        # Why a resource is not priced, or what its figures leave out.
        attr_accessor :reason

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a estimate_resource_estimate
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          EstimateResourceEstimate.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "allocatedFrom" => ->(n) { @allocated_from = n.get_collection_of_primitive_values(String) },
            "basis" => ->(n) { @basis = n.get_enum_value(QloudpulseApi::Generated::Models::EstimateResourceEstimateBasis) },
            "key" => ->(n) { @key = n.get_string_value },
            "method" => ->(n) { @method = n.get_string_value },
            "monthlyAfter" => ->(n) { @monthly_after = n.get_float_value },
            "monthlyBefore" => ->(n) { @monthly_before = n.get_float_value },
            "notes" => ->(n) { @notes = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::EstimateNote.create_from_discriminator_value(pn) }) },
            "pricedWith" => ->(n) { @priced_with = n.get_collection_of_primitive_values(String) },
            "reason" => ->(n) { @reason = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_collection_of_primitive_values("allocatedFrom", @allocated_from)
          writer.write_enum_value("basis", @basis)
          writer.write_string_value("key", @key)
          writer.write_string_value("method", @method)
          writer.write_float_value("monthlyAfter", @monthly_after)
          writer.write_float_value("monthlyBefore", @monthly_before)
          writer.write_collection_of_object_values("notes", @notes)
          writer.write_collection_of_primitive_values("pricedWith", @priced_with)
          writer.write_string_value("reason", @reason)
        end
      end
    end
  end
end
