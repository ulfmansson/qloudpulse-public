# frozen_string_literal: true

require "test_helper"

# Answers the library has to survive, decoded end to end through Kiota's generated models with a stubbed adapter.
class DecodeTest < Minitest::Test
  include Stub

  EXPORT_ID = "0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30"

  def test_an_export_with_null_fields_an_unknown_field_and_new_extensible_enum_values
    qp, = stubbed(API_KEY, json(
      "id" => EXPORT_ID, "kind" => "parquet", "from" => "2026-01", "to" => "2026-10", "state" => "archived",
      "reason" => nil, "requestedAt" => "2026-11-17T09:12:03Z", "startedAt" => nil, "finishedAt" => nil,
      "expiresAt" => "2026-11-24T09:12:03Z", "fileName" => nil, "sizeBytes" => nil, "file" => nil,
      "region" => "eu-north-1"
    ))
    exp = qp.v1.exports.by_id(EXPORT_ID).get.resume
    # In Ruby the contract's Export keeps its name; only TypeScript escapes it.
    assert_instance_of QloudpulseApi::Generated::Models::Export, exp
    assert_equal EXPORT_ID, exp.id.to_s
    assert_equal "parquet", exp.kind
    assert_equal "archived", exp.state
    assert_nil exp.reason
    assert_nil exp.started_at
    assert_nil exp.finished_at
    assert_nil exp.file_name
    assert_nil exp.size_bytes
    assert_nil exp.file
    assert_equal DateTime.parse("2026-11-17T09:12:03Z"), exp.requested_at
    assert_equal "eu-north-1", exp.additional_data["region"]
  end

  def test_allocation_daily_with_bill_status_null_and_a_value_it_does_not_know
    qp, queue = stubbed(API_KEY, json(
      "key" => "Team", "value" => "payments", "from" => "2026-11-01", "to" => "2026-11-04", "currency" => "USD",
      "days" => [
        { "day" => "2026-11-01", "direct" => "10.5", "shared" => "1.25", "total" => "11.75", "billStatus" => "final" },
        { "day" => "2026-11-02", "direct" => "9", "shared" => "1", "total" => "10", "billStatus" => nil },
        { "day" => "2026-11-03", "direct" => "8", "shared" => "0", "total" => "8", "billStatus" => "corrected" }
      ]
    ))
    config = MicrosoftKiotaAbstractions::RequestConfiguration.new
    params = QloudpulseApi::Generated::V1::Allocation::Daily::DailyRequestBuilder::DailyRequestBuilderGetQueryParameters.new
    params.value = "payments"
    params.from = Date.new(2026, 11, 1)
    params.to = Date.new(2026, 11, 4)
    config.query_parameters = params
    daily = qp.v1.allocation.daily.get(config).resume
    assert_equal ["final", nil, "corrected"], daily.days.map(&:bill_status)
    assert_equal "11.75", daily.days.first.total
    url = URI(queue.sent.first.url)
    assert_equal "/v1/allocation/daily", url.path
    assert_includes url.query, "value=payments"
  end

  def test_a_problem_with_a_type_it_does_not_know
    new_type = "https://qloudpulse.com/api-reference.html#problem-something-new"
    qp, = stubbed(API_KEY, json(
      { "type" => new_type, "title" => "Something new", "status" => 404, "detail" => "No such thing.", "hint" => "x" }, 404
    ))
    error = refusal { qp.v1.exports.by_id(EXPORT_ID).get.resume }
    assert_kind_of StandardError, error
    assert_equal new_type, error.type
    assert_equal 404, error.status
    assert_equal 404, error.response_status_code
    assert_equal "No such thing.", error.detail
    assert_equal "x", error.additional_data["hint"]
    assert_match(/404 Something new No such thing\./, error.message)
  end
end
