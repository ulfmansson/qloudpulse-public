# frozen_string_literal: true

module QloudpulseApi
  module Generated
    module Models
      # What the types were read from; pulumi when left out. With terraform or opentofu the types are a plan's, such as aws_db_instance, and the answer is in a plan's names: each type, and its attributes and references in snake_case.
      EstimateCatalogueQuestionTool = {
        Pulumi: "pulumi",
        Terraform: "terraform",
        Opentofu: "opentofu"
      }.freeze
    end
  end
end
