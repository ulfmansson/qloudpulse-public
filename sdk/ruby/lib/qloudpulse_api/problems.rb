# frozen_string_literal: true

# Refusals: the `type` URIs of the contract's `components.x-problems`, and the generated Problem as the one error
# every refusal becomes. Hand-written; test/problems_test.rb fails when these constants and
# sdk/contract/openapi.json disagree.
module QloudpulseApi
  # The `type` of each refusal the contract lists in `components.x-problems`. Tell refusals apart by `type`, never by
  # `title` or `detail`; a type not listed here may come later, so handle one you do not know by its `status`.
  module ProblemType
    NOT_AN_API_KEY = "https://qloudpulse.com/api-reference.html#problem-not-an-api-key"
    RATE_LIMITED = "https://qloudpulse.com/api-reference.html#problem-rate-limited"
    NOT_A_SOURCE_TOKEN = "https://qloudpulse.com/api-reference.html#problem-not-a-source-token"
    TOO_LARGE = "https://qloudpulse.com/api-reference.html#problem-too-large"
    TOO_MANY_EVENTS = "https://qloudpulse.com/api-reference.html#problem-too-many-events"
    EVENTS_REFUSED = "https://qloudpulse.com/api-reference.html#problem-events-refused"
    NOT_A_CATALOGUE_QUESTION = "https://qloudpulse.com/api-reference.html#problem-not-a-catalogue-question"
    UPDATE_THE_CLIENT = "https://qloudpulse.com/api-reference.html#problem-update-the-client"
    NOT_AN_ESTIMATE_REQUEST = "https://qloudpulse.com/api-reference.html#problem-not-an-estimate-request"
    TOO_MANY_ESTIMATES = "https://qloudpulse.com/api-reference.html#problem-too-many-estimates"
    NOT_YOUR_TOKEN = "https://qloudpulse.com/api-reference.html#problem-not-your-token"
    ADMINS_ONLY = "https://qloudpulse.com/api-reference.html#problem-admins-only"
    NOT_TAKING_BUNDLES = "https://qloudpulse.com/api-reference.html#problem-not-taking-bundles"
    NOT_THIS_SOURCE = "https://qloudpulse.com/api-reference.html#problem-not-this-source"
    ALREADY_DELIVERED = "https://qloudpulse.com/api-reference.html#problem-already-delivered"
    BUNDLE_TOO_LARGE = "https://qloudpulse.com/api-reference.html#problem-bundle-too-large"
    NOT_A_BUNDLE = "https://qloudpulse.com/api-reference.html#problem-not-a-bundle"
    BUNDLE_REFUSED = "https://qloudpulse.com/api-reference.html#problem-bundle-refused"
    NOT_HANDED_ON = "https://qloudpulse.com/api-reference.html#problem-not-handed-on"
    MEMBERS_UNAVAILABLE = "https://qloudpulse.com/api-reference.html#problem-members-unavailable"
    NOT_AN_EXPORT = "https://qloudpulse.com/api-reference.html#problem-not-an-export"
    NO_SUCH_EXPORT = "https://qloudpulse.com/api-reference.html#problem-no-such-export"
    EXPORT_BUSY = "https://qloudpulse.com/api-reference.html#problem-export-busy"
    EXPORT_NOT_READY = "https://qloudpulse.com/api-reference.html#problem-export-not-ready"
    WHOLE_COMPANY_ONLY = "https://qloudpulse.com/api-reference.html#problem-whole-company-only"
    NOT_ONE_COMPANY = "https://qloudpulse.com/api-reference.html#problem-not-one-company"
    AI_APP_SIGN_IN_OFF = "https://qloudpulse.com/api-reference.html#problem-ai-app-sign-in-off"
    SINGLE_SIGN_ON_REQUIRED = "https://qloudpulse.com/api-reference.html#problem-single-sign-on-required"
    SIGN_IN_NOT_CHECKED = "https://qloudpulse.com/api-reference.html#problem-sign-in-not-checked"
    INVALID_REPORT_QUERY = "https://qloudpulse.com/api-reference.html#problem-invalid-report-query"
    REPORT_NOT_FOUND = "https://qloudpulse.com/api-reference.html#problem-report-not-found"
    SCOPE_TOO_WIDE = "https://qloudpulse.com/api-reference.html#problem-scope-too-wide"
    UNSUPPORTED_REPORT_FORMAT = "https://qloudpulse.com/api-reference.html#problem-unsupported-report-format"
    INVALID_REPORT_DEFINITION = "https://qloudpulse.com/api-reference.html#problem-invalid-report-definition"
    STORAGE_UNREACHABLE = "https://qloudpulse.com/api-reference.html#problem-storage-unreachable"
    ARCHIVE_BUSY = "https://qloudpulse.com/api-reference.html#problem-archive-busy"
    NO_SUCH_MONTH = "https://qloudpulse.com/api-reference.html#problem-no-such-month"
    INVALID_WINDOW = "https://qloudpulse.com/api-reference.html#problem-invalid-window"
    NO_SUCH_TAG_KEY = "https://qloudpulse.com/api-reference.html#problem-no-such-tag-key"
    NOT_IN_YOUR_SCOPE = "https://qloudpulse.com/api-reference.html#problem-not-in-your-scope"
    STATEMENT_TOO_LARGE = "https://qloudpulse.com/api-reference.html#problem-statement-too-large"
    CONNECTIONS_NOT_KEPT_HERE = "https://qloudpulse.com/api-reference.html#problem-connections-not-kept-here"
    CONNECTIONS_UNAVAILABLE = "https://qloudpulse.com/api-reference.html#problem-connections-unavailable"
    NO_SUCH_CONNECTION = "https://qloudpulse.com/api-reference.html#problem-no-such-connection"
    INVALID_REQUEST = "https://qloudpulse.com/api-reference.html#problem-invalid-request"
    NO_SUCH_ROUTE = "https://qloudpulse.com/api-reference.html#problem-no-such-route"
    METHOD_NOT_ALLOWED = "https://qloudpulse.com/api-reference.html#problem-method-not-allowed"
    NOT_ACCEPTABLE = "https://qloudpulse.com/api-reference.html#problem-not-acceptable"
    UNSUPPORTED_MEDIA_TYPE = "https://qloudpulse.com/api-reference.html#problem-unsupported-media-type"

    # Every type above, by its name in the contract.
    ALL = constants(false).to_h { |name| [name.to_s.downcase.tr("_", "-"), const_get(name)] }.freeze
  end

  # RFC 9457's `type` for a refusal that carries no problem details of its own, such as a proxy's 502 page.
  ABOUT_BLANK = "about:blank"

  # Every refusal the client raises, documented for the route or not, is a QloudpulseApi::Problem: Kiota's generated
  # Problem (type, title, status, detail, instance, reasons, additional_data, response_status_code, response_headers).
  # `POST /v1/events` answers its own 400 with the events it refused, raised as Kiota's generated Ingested400Error.
  Problem = Generated::Models::Problem

  # A message that says what the refusal is: Kiota's Problem has none of its own.
  module ProblemMessage
    def message
      parts = [status || response_status_code, title, detail].compact
      "#{parts.join(" ")} (#{type || ABOUT_BLANK})"
    end
  end
  Generated::Models::Problem.prepend(ProblemMessage)
end
