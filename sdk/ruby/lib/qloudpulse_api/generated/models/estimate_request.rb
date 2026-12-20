# frozen_string_literal: true

require "microsoft_kiota_abstractions"

module QloudpulseApi
  module Generated
    module Models
      class EstimateRequest
        include MicrosoftKiotaAbstractions::Parsable

        # Parts of the answer the client understands. allocations: it shows a figure marked allocatedFrom apart and leaves it out of its totals; without it, such a figure is given in the reason of a not-priced answer.
        attr_accessor :features

        # Resource types in the change of the catalogue's providers but not in its types, with how many of each.
        attr_accessor :not_priced

        # The resources the change creates, updates, replaces or deletes, of the catalogue's types, and those it leaves the same: every one the preview lists (with --show-sames) or the plan lists (a plan lists every resource), so that the comment can give the whole stack's cost, or at least those a changed one refers to.
        attr_accessor :resources

        # The project and stack, such as shop/prod, from the resources' URNs (docs/adr/0133), or, for a plan, which names no project or workspace, what the client was told the plan is of. The stacks page lists estimates by it.
        attr_accessor :stack

        # false (qloudpulse-stack estimate --no-store): price the change and keep nothing, no estimate, no page, no point in the stack's history, and the answer says stored: false (docs/adr/0140). Left out or true: kept, with the names and URNs sent, unless the company keeps nothing for every run. An endpoint from before 2026-11-21 ignores it and keeps the estimate: the answer then carries estimateId and no stored, which a client that sent false must refuse.
        attr_accessor :store

        # What the change was read from: `pulumi preview --json`, or a plan as `terraform show -json` or `tofu show -json` writes it. A request read from a plan is in the plan's names and shape, as the catalogue answered a question with the same tool: each type by its Terraform name, attributes and references in snake_case, and a block as the list the plan writes. The endpoint turns it into the catalogue's own names before it prices or keeps it.
        attr_accessor :tool

        # Instantiates a new EstimateRequest and sets the default values.
        # @return a void
        def initialize
          @store = true
        end

        # Creates a new instance of the appropriate class based on discriminator value
        # @param parse_node The parse node to use to read the discriminator value and create the object
        # @return a estimate_request
        def self.create_from_discriminator_value(parse_node)
          raise StandardError, "parse_node cannot be null" if parse_node.nil?

          EstimateRequest.new
        end

        # The deserialization information for the current model
        # @return a i_dictionary
        def get_field_deserializers
          {
            "features" => ->(n) { @features = n.get_collection_of_primitive_values(String) },
            "notPriced" => ->(n) { @not_priced = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::EstimateRequestNotPriced.create_from_discriminator_value(pn) }) },
            "resources" => ->(n) { @resources = n.get_collection_of_object_values(->(pn) { QloudpulseApi::Generated::Models::EstimateResourceChange.create_from_discriminator_value(pn) }) },
            "stack" => ->(n) { @stack = n.get_string_value },
            "store" => ->(n) { @store = n.get_boolean_value },
            "tool" => ->(n) { @tool = n.get_enum_value(QloudpulseApi::Generated::Models::EstimateRequestTool) }
          }
        end

        # Serializes information the current object
        # @param writer Serialization writer to use to serialize this model
        # @return a void
        def serialize(writer)
          raise StandardError, "writer cannot be null" if writer.nil?

          writer.write_collection_of_primitive_values("features", @features)
          writer.write_collection_of_object_values("notPriced", @not_priced)
          writer.write_collection_of_object_values("resources", @resources)
          writer.write_string_value("stack", @stack)
          writer.write_boolean_value("store", @store)
          writer.write_enum_value("tool", @tool)
        end
      end
    end
  end
end
