# frozen_string_literal: true

require "faraday"
require "json"
require "time"
require "uri"

module QloudpulseApi
  # The layer's handlers in the client's Faraday stack. Each takes the request, calls the next, and may look at or
  # replace the response on the way back.
  module Middleware
    # Parses `Retry-After`, seconds or an HTTP date, into seconds from `now`; nil when absent or unreadable.
    def self.retry_after_seconds(value, now = Time.now)
      return nil if value.nil?

      text = value.to_s.strip
      return Integer(text, 10) if text.match?(/\A\d+\z/)

      [Time.httpdate(text) - now, 0].max
    rescue ArgumentError
      nil
    end

    # Sends `Authorization` only to the host the client was made for. Kiota's bearer provider leaves it off a request
    # to another host and its redirect handler drops it on a redirect to another origin; this sits last, just before
    # the adapter, so that no other path can carry it out.
    class HostGuard < Faraday::Middleware
      def initialize(app, options = {})
        super(app)
        @host = options.fetch(:host)
      end

      def call(env)
        host = env.url&.host&.downcase
        env.request_headers.delete("Authorization") unless host == @host
        @app.call(env)
      end
    end

    # A 429 waits out its `Retry-After` and is sent again, up to `max_retries` times; the last 429 is then handed back
    # and raised as a refusal. Only 429: Kiota's own retry handler, which also resends 503 and 504, is left out of the
    # stack, since a 503 here (such as `storage-unreachable`) is a refusal to read, not a request to wait.
    class RateLimitRetry < Faraday::Middleware
      def initialize(app, options = {})
        super(app)
        @max_retries = options.fetch(:max_retries)
        @max_wait = options.fetch(:max_wait)
        @default_wait = options.fetch(:default_wait)
        @sleep = options.fetch(:sleep)
      end

      def call(env)
        body = env.request_body
        body = body.read if body.respond_to?(:read)
        attempt = 0
        loop do
          request = Faraday::Env.from(env)
          request.request_body = body
          response = @app.call(request)
          return response if response.status != 429 || attempt >= @max_retries

          wait = Middleware.retry_after_seconds(response.headers["Retry-After"]) || @default_wait
          return response if wait > @max_wait

          @sleep.call(wait)
          attempt += 1
        end
      end
    end

    # Reports a `Deprecation` or `Sunset` header once per process, with Kernel#warn (Ruby's own deprecation category
    # is off by default, so it is not used). /v1 carries them for a year before anything in it is taken away.
    class DeprecationReporter < Faraday::Middleware
      LOCK = Mutex.new
      @reported = false

      class << self
        # For tests only: forget that a deprecation was reported, so the next one is reported again.
        def reset!
          LOCK.synchronize { @reported = false }
        end

        def report_once
          first = LOCK.synchronize do
            next false if @reported

            @reported = true
          end
          yield if first
        end
      end

      def call(env)
        response = @app.call(env)
        deprecation = response.headers["Deprecation"]
        sunset = response.headers["Sunset"]
        unless deprecation.nil? && sunset.nil?
          self.class.report_once do
            said = [deprecation && "Deprecation: #{deprecation}", sunset && "Sunset: #{sunset}"].compact.join(", ")
            Kernel.warn("qloudpulse API: #{env.url&.path} answered with #{said}. This version of the API is going away; " \
                        "see https://qloudpulse.com/api-reference.html and update the qloudpulse_api gem.")
          end
        end
        response
      end
    end

    # Gives every 4xx or 5xx a body Kiota can read as a Problem. One with a JSON body is left as it came; one with
    # none, or with something else (a proxy's HTML page, plain text), gets problem details of its own: `about:blank`
    # and the status, RFC 9457's way of saying the status is all there is.
    class ProblemBody < Faraday::Middleware
      def call(env)
        response = @app.call(env)
        return response if response.status < 400 || json?(response.headers["Content-Type"])

        problem = { "type" => ABOUT_BLANK, "status" => response.status }
        reason = response.env.reason_phrase
        problem["title"] = reason unless reason.nil? || reason.empty?
        response.env.response_headers["Content-Type"] = "application/problem+json"
        response.env.response_headers.delete("Content-Length")
        response.env.response_headers.delete("Content-Encoding")
        response.env.response_body = JSON.generate(problem)
        response
      end

      private

      def json?(content_type)
        return false if content_type.nil?

        media = content_type.split(";").first.to_s.strip.downcase
        media == "application/json" || (media.start_with?("application/") && media.end_with?("+json"))
      end
    end
  end
end
