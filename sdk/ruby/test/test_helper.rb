# frozen_string_literal: true

require "minitest/autorun"
require "json"
require "qloudpulse_api"

# A Faraday adapter standing in for the network: answers each request with the next queued answer and records what
# was sent. No live API.
class StubAdapter < Faraday::Adapter
  Sent = Struct.new(:method, :url, :headers, :body)

  def initialize(app, queue)
    super(app)
    @queue = queue
  end

  def call(env)
    super
    @queue.sent << Sent.new(env.method, env.url.to_s, env.request_headers.dup, env.request_body)
    answer = @queue.answers.shift
    raise "stub: no answer left for #{env.method} #{env.url}" if answer.nil?

    status, headers, body, reason = answer
    save_response(env, status, body, headers, reason)
    @app.call(env)
  end
end

StubQueue = Struct.new(:answers, :sent)

module Stub
  API_KEY = "qpk_testco.k1.not-a-real-secret"
  SOURCE_TOKEN = "qpev_testco.s1.not-a-real-secret"

  def json(body, status = 200, headers = {})
    content_type = status >= 400 ? "application/problem+json" : "application/json"
    [status, { "Content-Type" => content_type }.merge(headers), JSON.generate(body)]
  end

  # A client whose requests go to the queued answers; returns [client, queue, waits].
  def stubbed(token, *answers, **options)
    queue = StubQueue.new(answers, [])
    waits = []
    client = QloudpulseApi.client(token, adapter: [StubAdapter, queue], sleep: ->(s) { waits << s }, **options)
    [client, queue, waits]
  end

  def refusal
    yield
    flunk "expected a refusal"
  rescue QloudpulseApi::Problem => e
    e
  end
end
