# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class EstimateResourceChange
        include MicrosoftKiotaAbstractions::Parsable

        # The priced attributes after the change; null for a delete. One neither side's inputs set comes from the old state's outputs; for a resource left the same, from its outputs where its inputs leave one out.
        attr_accessor :after

        # The priced attributes before the change, from the old state's inputs, and its outputs where the inputs leave one out; null for a create.
        attr_accessor :before

        # same: left as it is. Answered too, with the same figure before and after and no notes, so that the client can add up what the stack costs; a changed resource that refers to it is priced with it.
        attr_accessor :change

        # r + the first 16 hex digits of the SHA-256 of the resource's Pulumi URN or, from a plan, of its address in the plan, such as module.db.aws_db_instance.main[0]. The answer names the resource by it.
        attr_accessor :key

        # What the resource is called: from a preview, the name its URN ends with, such as orders-db; from a plan, its address. Kept with the estimate and shown on its page and its stack's (docs/adr/0140). Left out by a client from before 2026-11-21, and with --no-store.
        attr_accessor :name

        # For each of the catalogue's references of this type, the key of the resource it names, such as an ECS service's task definition, or, for an attribute that is a list of resources, their keys in the order of its items, such as the capacity providers of an ECS service's capacityProviderStrategies (one key for each strategy, in the strategy's order; an endpoint from before 2026-11-19 takes single keys only).
        attr_accessor :references

        # The AWS region, the first of: the resource's own region, its provider's, --region, the stack's aws:region, AWS_REGION, AWS_DEFAULT_REGION, and the region of the AWS profile in use on the machine the client runs on. Null when none of them names one; such a resource cannot be priced.
        attr_accessor :region

        # The cloud ID of a resource that exists before the change. Sent only with --with-resource-ids.
        attr_accessor :resource_id

        # The Pulumi type token, such as aws:rds/instance:Instance, or, from a plan, the Terraform type, such as aws_db_instance.
        attr_accessor :type

        # Priced attributes whose value after the change is known only after apply, or is a secret. Their values are not sent. From a plan: only those the configuration sets from a value not yet known, or that the plan marks sensitive. An attribute the configuration leaves out and the provider fills in after apply is left out here too, as a preview's inputs leave it out, so that it is priced by AWS's default.
        attr_accessor :unknown

        # The resource's Pulumi URN, whose SHA-256 the key starts. Kept beside the name (docs/adr/0140). Never from a plan, which has none.
        attr_accessor :urn

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a estimate_resource_change
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          EstimateResourceChange.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "after" => ->(n) { @after = n.get_object_value(->(pn) { QloudpulseApi::Generated::Models::EstimateResourceChangeAfter.create_from_discriminator_value(pn) }) },
            "before" => ->(n) { @before = n.get_object_value(->(pn) { QloudpulseApi::Generated::Models::EstimateResourceChangeBefore.create_from_discriminator_value(pn) }) },
            "change" => ->(n) { @change = n.get_enum_value(QloudpulseApi::Generated::Models::EstimateResourceChangeChange) },
            "key" => ->(n) { @key = n.get_string_value },
            "name" => ->(n) { @name = n.get_string_value },
            "references" => ->(n) { @references = n.get_object_value(->(pn) { QloudpulseApi::Generated::Models::EstimateResourceChangeReferences.create_from_discriminator_value(pn) }) },
            "region" => ->(n) { @region = n.get_string_value },
            "resourceId" => ->(n) { @resource_id = n.get_string_value },
            "type" => ->(n) { @type = n.get_string_value },
            "unknown" => ->(n) { @unknown = n.get_collection_of_primitive_values(String) },
            "urn" => ->(n) { @urn = n.get_string_value }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_object_value("after", @after)
          writer.write_object_value("before", @before)
          writer.write_enum_value("change", @change)
          writer.write_string_value("key", @key)
          writer.write_string_value("name", @name)
          writer.write_object_value("references", @references)
          writer.write_string_value("region", @region)
          writer.write_string_value("resourceId", @resource_id)
          writer.write_string_value("type", @type)
          writer.write_collection_of_primitive_values("unknown", @unknown)
          writer.write_string_value("urn", @urn)
        end
      end
    end
  end
end
