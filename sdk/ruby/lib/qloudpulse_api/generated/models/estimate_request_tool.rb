# frozen_string_literal: true

module QloudpulseApi
  module Generated
    module Models
      # What the change was read from: `pulumi preview --json`, or a plan as `terraform show -json` or `tofu show -json` writes it. A request read from a plan is in the plan's names and shape, as the catalogue answered a question with the same tool: each type by its Terraform name, attributes and references in snake_case, and a block as the list the plan writes. The endpoint turns it into the catalogue's own names before it prices or keeps it.
      EstimateRequestTool = {
        Pulumi: "pulumi",
        Terraform: "terraform",
        Opentofu: "opentofu"
      }.freeze
    end
  end
end
