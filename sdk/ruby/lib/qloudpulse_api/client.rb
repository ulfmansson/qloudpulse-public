# frozen_string_literal: true

require "faraday"
require "uri"
require "microsoft_kiota_abstractions"
require "microsoft_kiota_faraday"

module QloudpulseApi
  # Where the hosted API answers. A self-hosted install gives its own.
  DEFAULT_BASE_URL = "https://api.qloudpulse.com"

  TOKEN = /\A(qpk|qpev)_\S+\z/.freeze

  # Hands Kiota's bearer provider the token for the base URL's host and nothing for any other.
  class TokenProvider
    include MicrosoftKiotaAbstractions::AccessTokenProvider

    def initialize(token, host)
      @token = token
      @host_validator = MicrosoftKiotaAbstractions::AllowedHostsValidator.new([host])
    end

    def get_authorization_token(uri, _additional_properties = {})
      Fiber.new { @host_validator.url_host_valid?(uri.to_s) ? @token : nil }
    end
  end

  # Kiota's Faraday adapter with every refusal raised as a Problem: the routes' documented statuses keep their mapping
  # to the generated Problem, an undocumented one is read as a Problem too (`XXX`), and the bare ApiError Kiota raises
  # when there is nothing to read becomes a Problem with the status. Another documented error, such as
  # `POST /v1/events`' Ingested400Error, is left alone.
  class RequestAdapter < MicrosoftKiotaFaraday::FaradayRequestAdapter
    PROBLEM = ->(parse_node) { Generated::Models::Problem.create_from_discriminator_value(parse_node) }

    %i[send_async send_collection_async send_collection_of_primitive_async send_primitive_async
       send_no_response_content_async].each do |name|
      define_method(name) do |*args|
        args[-1] = { "XXX" => PROBLEM }.merge(args[-1] || {})
        inner = super(*args)
        Fiber.new do
          begin
            inner.resume
          rescue MicrosoftKiotaAbstractions::ApiError => e
            raise as_problem(e)
          end
        end
      end
    end

    private

    def as_problem(error)
      if error.is_a?(Generated::Models::Problem)
        error.status ||= error.response_status_code
        return error
      end
      return error unless error.instance_of?(MicrosoftKiotaAbstractions::ApiError) && error.response_status_code

      problem = Generated::Models::Problem.new
      problem.type = ABOUT_BLANK
      problem.status = error.response_status_code
      problem.response_status_code = error.response_status_code
      problem.response_headers = error.response_headers
      problem
    end
  end

  # A client for qloudpulse's public API (`/v1`), with one of your company's tokens: an API key (`qpk_...`), which
  # reads reports, costs, connections and exports, or an event source's or member's token (`qpev_...`), which sends
  # events and estimates. The token is sent as `Authorization: Bearer` to the base URL's host and nowhere else, and
  # only over https (or to localhost).
  #
  #   qp = QloudpulseApi.client(ENV.fetch("QLOUDPULSE_API_KEY"))
  #   reports = qp.v1.reports.get.resume
  #
  # Options: base_url (default https://api.qloudpulse.com), max_retries (429s sent again, default 3),
  # max_retry_after (the longest Retry-After waited out, in seconds, default 120), adapter (the Faraday adapter and
  # its arguments, default Faraday.default_adapter). `sleep` is for tests.
  def self.client(token, base_url: DEFAULT_BASE_URL, max_retries: 3, max_retry_after: 120, adapter: nil,
                  sleep: Kernel.method(:sleep))
    unless token.is_a?(String) && TOKEN.match?(token)
      raise ArgumentError, "qloudpulse: the token has to be an API key (qpk_...) or an event source's or member's token (qpev_...)"
    end

    url = URI.parse(base_url)
    raise ArgumentError, "qloudpulse: the base URL has to be https (or http to localhost)" unless url.is_a?(URI::HTTP) && url.host
    raise ArgumentError, "qloudpulse: the base URL cannot hold a user name or password" if url.userinfo
    raise ArgumentError, "qloudpulse: the base URL cannot hold a query or a fragment" if url.query || url.fragment

    host = url.host.downcase
    local = %w[localhost 127.0.0.1 ::1 [::1]].include?(host)
    raise ArgumentError, "qloudpulse: the base URL has to be https (or http to localhost)" unless url.scheme == "https" || local
    raise ArgumentError, "qloudpulse: max_retries has to be a whole number, 0 or more" unless max_retries.is_a?(Integer) && max_retries >= 0
    raise ArgumentError, "qloudpulse: max_retry_after has to be 0 or more" unless max_retry_after.is_a?(Numeric) && max_retry_after >= 0

    # Kiota's default stack (KiotaClientFactory.get_default_middleware) with its RetryHandler replaced by the layer's
    # 429 handler, and the layer's handlers around the call.
    connection = Faraday::Connection.new(nil, request: { context: {} }) do |builder|
      builder.ssl.verify = true
      builder.use MicrosoftKiotaFaraday::Middleware::ParametersNameDecodingHandler
      builder.use MicrosoftKiotaFaraday::Middleware::UserAgentHandler
      builder.use MicrosoftKiotaFaraday::Middleware::RedirectHandler
      builder.use Middleware::RateLimitRetry, max_retries: max_retries, max_wait: max_retry_after, default_wait: 60, sleep: sleep
      builder.use Middleware::DeprecationReporter
      builder.use Middleware::ProblemBody
      builder.use MicrosoftKiotaFaraday::Middleware::HeadersInspectionHandler
      builder.use MicrosoftKiotaFaraday::Middleware::BodyInspectionHandler
      builder.use Middleware::HostGuard, host: host
      builder.adapter(*(adapter || [Faraday.default_adapter]))
    end

    auth = MicrosoftKiotaAbstractions::BaseBearerTokenAuthenticationProvider.new(TokenProvider.new(token, host))
    request_adapter = RequestAdapter.new(auth, nil, nil, connection)
    request_adapter.set_base_url(base_url.sub(%r{/+\z}, ""))
    Generated::QloudpulseClient.new(request_adapter)
  end
end
