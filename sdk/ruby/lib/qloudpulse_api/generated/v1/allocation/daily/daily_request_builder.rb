# frozen_string_literal: true

require "microsoft_kiota_abstractions"
require_relative "../../../models/models"

module QloudpulseApi
  module Generated
    module V1
      module Allocation
        module Daily
          # Builds and executes requests for operations under #v1#allocation#daily
          class DailyRequestBuilder < MicrosoftKiotaAbstractions::BaseRequestBuilder
            # Instantiates a new DailyRequestBuilder and sets the default values.
            # @param path_parameters Path parameters for the request
            # @param request_adapter The request adapter to use to execute the requests.
            # @return a void
            def initialize(path_parameters, request_adapter)
              super(path_parameters, request_adapter, "{+baseurl}/v1/allocation/daily?from={from}&to={to}&value={value}{&cloud*,key*}")
            end

            # What one value of a tag key cost each day: its direct cost, its share of the key's shared costs and their sum, for a portal such as Backstage that draws days. A month's shares are the statement's (`GET /v1/allocation`), laid over the days the shared cost ran: a day's share is the value's fraction of the shared cost's month times what the shared cost took that day. A value's days in a month add up to its share in the statement exactly when the window holds the whole month. What rounding leaves over is on the last day of the month the report holds, so a window that ends mid-month can fall a few millionths short. This month's fractions are the projection's, so a past day of this month can change until the month ends. Each day the report holds is there, with zeros on a day the value had nothing, and `billStatus` says whether its figures can still change: the last complete day is the last that is not `run-rate`. With `cloud`, a day is `final` only when every one of the clouds asked for says so, `run-rate` when one of them has an estimate for it, and null when one of them does not say.
            # @param request_configuration Configuration for the request such as headers, query parameters, and middleware options.
            # @return a Fiber of allocation_daily
            def get(request_configuration = nil)
              request_info = to_get_request_information(request_configuration)
              error_mapping = {}
              error_mapping["400"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
              error_mapping["401"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
              error_mapping["403"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
              error_mapping["404"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
              error_mapping["422"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
              error_mapping["429"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
              @request_adapter.send_async(request_info, ->(pn) { QloudpulseApi::Generated::Models::AllocationDaily.create_from_discriminator_value(pn) }, error_mapping)
            end

            # What one value of a tag key cost each day: its direct cost, its share of the key's shared costs and their sum, for a portal such as Backstage that draws days. A month's shares are the statement's (`GET /v1/allocation`), laid over the days the shared cost ran: a day's share is the value's fraction of the shared cost's month times what the shared cost took that day. A value's days in a month add up to its share in the statement exactly when the window holds the whole month. What rounding leaves over is on the last day of the month the report holds, so a window that ends mid-month can fall a few millionths short. This month's fractions are the projection's, so a past day of this month can change until the month ends. Each day the report holds is there, with zeros on a day the value had nothing, and `billStatus` says whether its figures can still change: the last complete day is the last that is not `run-rate`. With `cloud`, a day is `final` only when every one of the clouds asked for says so, `run-rate` when one of them has an estimate for it, and null when one of them does not say.
            # @param request_configuration Configuration for the request such as headers, query parameters, and middleware options.
            # @return a request_information
            def to_get_request_information(request_configuration = nil)
              request_info = MicrosoftKiotaAbstractions::RequestInformation.new
              unless request_configuration.nil?
                request_info.add_headers_from_raw_object(request_configuration.headers)
                request_info.set_query_string_parameters_from_raw_object(request_configuration.query_parameters)
                request_info.add_request_options(request_configuration.options)
              end
              request_info.url_template = @url_template
              request_info.path_parameters = @path_parameters
              request_info.http_method = :GET
              request_info.headers.try_add("Accept", "application/json")
              request_info
            end

            # Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
            # @param raw_url The raw URL to use for the request builder.
            # @return a daily_request_builder
            def with_url(raw_url)
              raise StandardError, "raw_url cannot be null" if raw_url.nil?

              DailyRequestBuilder.new(raw_url, @request_adapter)
            end

            # What one value of a tag key cost each day: its direct cost, its share of the key's shared costs and their sum, for a portal such as Backstage that draws days. A month's shares are the statement's (`GET /v1/allocation`), laid over the days the shared cost ran: a day's share is the value's fraction of the shared cost's month times what the shared cost took that day. A value's days in a month add up to its share in the statement exactly when the window holds the whole month. What rounding leaves over is on the last day of the month the report holds, so a window that ends mid-month can fall a few millionths short. This month's fractions are the projection's, so a past day of this month can change until the month ends. Each day the report holds is there, with zeros on a day the value had nothing, and `billStatus` says whether its figures can still change: the last complete day is the last that is not `run-rate`. With `cloud`, a day is `final` only when every one of the clouds asked for says so, `run-rate` when one of them has an estimate for it, and null when one of them does not say.
            class DailyRequestBuilderGetQueryParameters
              # `all` for every cloud's cost, or one cloud's key, such as `azure`. Without it, AWS's alone, as before this parameter was added. A cloud from an uploaded bill that `/v1/connections` has no key for is counted in `all` only. In work: cost from clouds other than AWS is not read here yet. Until it is, `all` gives AWS's figures alone, and another cloud's key gives no cost.
              attr_accessor :cloud

              # The first day, in UTC.
              attr_accessor :from

              # A tag key. Without it, `Team` when your bill has it, else the first key.
              attr_accessor :key

              # The day after the last, in UTC. The window lies within this month and the twelve before it, so it ends at the first day of next month at the latest.
              attr_accessor :to

              # One of the key's values, such as a team's name, or `(untagged)` for the cost without one. Never empty.
              attr_accessor :value
            end
          end
        end
      end
    end
  end
end
