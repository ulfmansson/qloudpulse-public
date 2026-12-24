# frozen_string_literal: true

require "test_helper"

# The ProblemType constants are exactly the contract's components.x-problems.
class ProblemsTest < Minitest::Test
  def test_problem_type_lists_every_type_in_x_problems
    contract = JSON.parse(File.read(File.expand_path("../../contract/openapi.json", __dir__)))
    expected = contract["components"]["x-problems"].transform_values { |p| p["type"] }
    assert_equal expected, QloudpulseApi::ProblemType::ALL
  end
end
