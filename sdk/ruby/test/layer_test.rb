# frozen_string_literal: true

require "test_helper"

# The thin layer against a stubbed adapter: the token and its host, refusals, 429s and deprecation warnings.
class LayerTest < Minitest::Test
  include Stub

  REPORTS = { "reports" => [] }.freeze
  PT = QloudpulseApi::ProblemType

  def setup
    QloudpulseApi::Middleware::DeprecationReporter.reset!
  end

  def event(title)
    e = QloudpulseApi::Generated::Models::Event.new
    e.title = title
    e.service = "payments"
    body = QloudpulseApi::Generated::V1::Events::EventsPostRequestBody.new
    body.event = e
    body
  end

  def rate_limited(retry_after = nil)
    json({ "type" => PT::RATE_LIMITED, "title" => "Too many requests", "status" => 429 }, 429,
         retry_after.nil? ? {} : { "Retry-After" => retry_after })
  end

  # --- the token ---

  def test_refuses_a_token_that_is_neither_qpk_nor_qpev
    ["", "Bearer qpk_x", "qpx_abc", "qpk_", "sk_live_abc", "qpk_a b", nil].each do |token|
      assert_raises(ArgumentError, token.inspect) { QloudpulseApi.client(token) }
    end
  end

  def test_an_api_key_is_sent_as_a_bearer_token_to_the_default_host
    qp, queue = stubbed(API_KEY, json(REPORTS))
    qp.v1.reports.get.resume
    assert_equal "https://api.qloudpulse.com/v1/reports", queue.sent[0].url
    assert_equal "Bearer #{API_KEY}", queue.sent[0].headers["Authorization"]
  end

  def test_a_source_token_is_sent_with_a_post_of_events
    qp, queue = stubbed(SOURCE_TOKEN, json({ "accepted" => 1 }, 202))
    qp.v1.events.post(event("payments 1.2")).resume
    assert_equal :post, queue.sent[0].method
    assert_equal "https://api.qloudpulse.com/v1/events", queue.sent[0].url
    assert_equal "Bearer #{SOURCE_TOKEN}", queue.sent[0].headers["Authorization"]
    assert_equal "payments 1.2", JSON.parse(queue.sent[0].body)["title"]
  end

  def test_a_self_hosted_base_url_is_used_path_and_all
    qp, queue = stubbed(API_KEY, json(REPORTS), base_url: "https://qloudpulse.example.com/api/")
    qp.v1.reports.get.resume
    assert_equal "https://qloudpulse.example.com/api/v1/reports", queue.sent[0].url
    assert_equal "Bearer #{API_KEY}", queue.sent[0].headers["Authorization"]
  end

  def test_refuses_plain_http_a_user_name_or_a_query_in_the_base_url
    ["http://api.qloudpulse.com", "https://someone@api.qloudpulse.com", "https://api.qloudpulse.com/?x=1", "ftp://x"].each do |url|
      assert_raises(ArgumentError, url) { QloudpulseApi.client(API_KEY, base_url: url) }
    end
  end

  def test_plain_http_is_allowed_to_localhost
    qp, queue = stubbed(API_KEY, json(REPORTS), base_url: "http://localhost:8080")
    qp.v1.reports.get.resume
    assert_equal "http://localhost:8080/v1/reports", queue.sent[0].url
    assert_equal "Bearer #{API_KEY}", queue.sent[0].headers["Authorization"]
  end

  def test_the_token_does_not_follow_a_redirect_to_another_host
    qp, queue = stubbed(API_KEY, [302, { "Location" => "https://elsewhere.example.net/v1/reports" }, ""], json(REPORTS))
    qp.v1.reports.get.resume
    assert_equal 2, queue.sent.size
    assert_equal "Bearer #{API_KEY}", queue.sent[0].headers["Authorization"]
    assert_equal "https://elsewhere.example.net/v1/reports", queue.sent[1].url
    assert_nil queue.sent[1].headers["Authorization"]
  end

  def test_the_token_follows_a_redirect_on_the_same_host
    qp, queue = stubbed(API_KEY, [307, { "Location" => "/v1/reports?moved=1" }, ""], json(REPORTS))
    qp.v1.reports.get.resume
    assert_equal "https://api.qloudpulse.com/v1/reports?moved=1", queue.sent[1].url
    assert_equal "Bearer #{API_KEY}", queue.sent[1].headers["Authorization"]
  end

  # --- refusals ---

  def test_a_documented_refusal_is_a_problem_with_the_contracts_type
    qp, = stubbed(API_KEY, json({ "type" => PT::NOT_AN_API_KEY, "title" => "Not an API key", "status" => 401 }, 401))
    error = refusal { qp.v1.reports.get.resume }
    assert_equal PT::NOT_AN_API_KEY, error.type
    assert_equal 401, error.status
    assert_match(/\A401 Not an API key/, error.message)
  end

  def test_an_undocumented_status_with_problem_details_is_the_same_problem
    # GET /v1/reports documents 401 and 429 only.
    qp, = stubbed(API_KEY, json({ "type" => PT::STORAGE_UNREACHABLE, "status" => 503 }, 503))
    error = refusal { qp.v1.reports.get.resume }
    assert_equal PT::STORAGE_UNREACHABLE, error.type
    assert_equal 503, error.response_status_code
  end

  def test_an_undocumented_status_with_an_html_page_is_about_blank
    qp, = stubbed(API_KEY, [502, { "Content-Type" => "text/html" }, "<html>Bad gateway</html>", "Bad Gateway"])
    error = refusal { qp.v1.reports.get.resume }
    assert_equal QloudpulseApi::ABOUT_BLANK, error.type
    assert_equal 502, error.status
    assert_equal "Bad Gateway", error.title
  end

  def test_an_undocumented_status_with_no_body_is_about_blank
    qp, = stubbed(API_KEY, [500, {}, ""])
    error = refusal { qp.v1.reports.get.resume }
    assert_equal QloudpulseApi::ABOUT_BLANK, error.type
    assert_equal 500, error.status
  end

  def test_a_problem_body_without_status_gets_the_http_status
    qp, = stubbed(API_KEY, json({ "type" => "https://qloudpulse.com/api-reference.html#problem-new" }, 418))
    assert_equal 418, refusal { qp.v1.reports.get.resume }.status
  end

  def test_events_400_with_the_refused_events_is_kiotas_ingested_not_a_problem
    qp, = stubbed(SOURCE_TOKEN, json({ "accepted" => 0, "problems" => [{ "index" => 0, "reasons" => ["title is empty"] }] }, 400))
    error = assert_raises(QloudpulseApi::Generated::V1::Events::Ingested400Error) { qp.v1.events.post(event("")).resume }
    refute_kind_of QloudpulseApi::Problem, error
    assert_equal 400, error.response_status_code
  end

  # --- 429 ---

  def test_a_429_is_sent_again_after_its_retry_after
    qp, queue, waits = stubbed(API_KEY, rate_limited("2"), rate_limited("1"), json(REPORTS))
    refute_nil qp.v1.reports.get.resume
    assert_equal 3, queue.sent.size
    assert_equal [2, 1], waits
  end

  def test_a_post_is_sent_again_with_its_body
    qp, queue, = stubbed(SOURCE_TOKEN, rate_limited("1"), json({ "accepted" => 1 }, 202))
    qp.v1.events.post(event("again")).resume
    assert_equal 2, queue.sent.size
    assert_equal queue.sent[0].body, queue.sent[1].body
    assert_equal "again", JSON.parse(queue.sent[1].body)["title"]
  end

  def test_a_429_is_raised_once_the_retries_are_spent
    qp, queue, waits = stubbed(API_KEY, rate_limited("1"), rate_limited("1"), rate_limited("1"), max_retries: 2)
    error = refusal { qp.v1.reports.get.resume }
    assert_equal 3, queue.sent.size
    assert_equal 2, waits.size
    assert_equal PT::RATE_LIMITED, error.type
  end

  def test_max_retries_zero_raises_the_first_429
    qp, queue, waits = stubbed(API_KEY, rate_limited("1"), max_retries: 0)
    refusal { qp.v1.reports.get.resume }
    assert_equal 1, queue.sent.size
    assert_empty waits
  end

  def test_a_retry_after_longer_than_max_retry_after_is_raised_at_once
    qp, queue, waits = stubbed(API_KEY, rate_limited("600"))
    refusal { qp.v1.reports.get.resume }
    assert_equal 1, queue.sent.size
    assert_empty waits
  end

  def test_a_429_without_retry_after_waits_a_minute
    qp, _, waits = stubbed(API_KEY, rate_limited, json(REPORTS))
    qp.v1.reports.get.resume
    assert_equal [60], waits
  end

  def test_retry_after_is_read_as_seconds_or_as_an_http_date
    now = Time.utc(2026, 12, 20, 10, 0, 0)
    m = QloudpulseApi::Middleware
    assert_equal 30, m.retry_after_seconds("30", now)
    assert_equal 5, m.retry_after_seconds("Sun, 20 Dec 2026 10:00:05 GMT", now)
    assert_equal 0, m.retry_after_seconds("Sun, 20 Dec 2026 09:00:00 GMT", now)
    assert_nil m.retry_after_seconds("soon", now)
    assert_nil m.retry_after_seconds(nil, now)
  end

  def test_a_503_is_not_retried
    qp, queue, waits = stubbed(API_KEY, json({ "type" => PT::STORAGE_UNREACHABLE, "status" => 503 }, 503, "Retry-After" => "1"))
    refusal { qp.v1.reports.get.resume }
    assert_equal 1, queue.sent.size
    assert_empty waits
  end

  # --- Deprecation and Sunset ---

  def test_a_deprecation_header_is_reported_once_per_process
    headers = { "Deprecation" => "@1798761600", "Sunset" => "Mon, 01 Jan 2029 00:00:00 GMT" }
    qp, = stubbed(API_KEY, json(REPORTS, 200, headers), json(REPORTS, 200, headers))
    other, = stubbed(API_KEY, json(REPORTS, 200, headers))
    _, err = capture_io do
      qp.v1.reports.get.resume
      qp.v1.reports.get.resume
      other.v1.reports.get.resume
    end
    assert_equal 1, err.scan("qloudpulse API:").size
    assert_match(%r{/v1/reports answered with Deprecation: @1798761600, Sunset: Mon, 01 Jan 2029}, err)
  end

  def test_a_sunset_header_alone_is_reported_too
    qp, = stubbed(API_KEY, json(REPORTS, 200, "Sunset" => "Mon, 01 Jan 2029 00:00:00 GMT"))
    _, err = capture_io { qp.v1.reports.get.resume }
    assert_match(/Sunset: Mon, 01 Jan 2029/, err)
  end

  def test_no_warning_without_the_headers
    qp, = stubbed(API_KEY, json(REPORTS))
    _, err = capture_io { qp.v1.reports.get.resume }
    refute_match(/qloudpulse API:/, err)
  end
end
