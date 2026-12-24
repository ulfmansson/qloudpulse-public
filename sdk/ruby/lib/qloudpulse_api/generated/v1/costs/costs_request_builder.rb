# frozen_string_literal: true

require "microsoft_kiota_abstractions"
require_relative "../../models/models"
require_relative "./costs"

module QloudpulseApi
  module Generated
    module V1
      module Costs
        # Builds and executes requests for operations under #v1#costs
        class CostsRequestBuilder < MicrosoftKiotaAbstractions::BaseRequestBuilder
          # Instantiates a new CostsRequestBuilder and sets the default values.
          # @param path_parameters Path parameters for the request
          # @param request_adapter The request adapter to use to execute the requests.
          # @return a void
          def initialize(path_parameters, request_adapter)
            super(path_parameters, request_adapter, "{+baseurl}/v1/costs?from={from}&to={to}{&exclude*,filter*,grain*,groupBy*,limit*}")
          end

          # What your clouds billed for a window, by day or by month, grouped by the FOCUS columns you name, every cloud in one answer. It is the bill as it is held, not a view of it: month to date, a share or the week's biggest rise is your own arithmetic over these rows. A row grouped by `ProviderName` also has `provider`, the catalogue key `/v1/connections` uses, so a client can put a cloud's cost beside its connection. Each row is in its own `BillingCurrency`, and amounts in different currencies are never added together. `complete` says, for each provider with rows in the window, the last day its bill holds within your filters, whatever the window's end: a day after it has no figures yet, which is not the same as costing nothing. An empty window is an answer with no rows. A key narrowed to a group reads the rows of the accounts its group grants, matched on `SubAccountId`, and a group that grants no accounts reads no rows; a group that grants by tag is refused, since the bill has no tag column to narrow it by.
          # @param request_configuration Configuration for the request such as headers, query parameters, and middleware options.
          # @return a Fiber of costs
          def get(request_configuration = nil)
            request_info = to_get_request_information(request_configuration)
            error_mapping = {}
            error_mapping["400"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["401"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["403"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["429"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            @request_adapter.send_async(request_info, ->(pn) { QloudpulseApi::Generated::Models::Costs.create_from_discriminator_value(pn) }, error_mapping)
          end

          # What your clouds billed for a window, by day or by month, grouped by the FOCUS columns you name, every cloud in one answer. It is the bill as it is held, not a view of it: month to date, a share or the week's biggest rise is your own arithmetic over these rows. A row grouped by `ProviderName` also has `provider`, the catalogue key `/v1/connections` uses, so a client can put a cloud's cost beside its connection. Each row is in its own `BillingCurrency`, and amounts in different currencies are never added together. `complete` says, for each provider with rows in the window, the last day its bill holds within your filters, whatever the window's end: a day after it has no figures yet, which is not the same as costing nothing. An empty window is an answer with no rows. A key narrowed to a group reads the rows of the accounts its group grants, matched on `SubAccountId`, and a group that grants no accounts reads no rows; a group that grants by tag is refused, since the bill has no tag column to narrow it by.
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
          # @return a costs_request_builder
          def with_url(raw_url)
            raise StandardError, "raw_url cannot be null" if raw_url.nil?

            CostsRequestBuilder.new(raw_url, @request_adapter)
          end

          # What your clouds billed for a window, by day or by month, grouped by the FOCUS columns you name, every cloud in one answer. It is the bill as it is held, not a view of it: month to date, a share or the week's biggest rise is your own arithmetic over these rows. A row grouped by `ProviderName` also has `provider`, the catalogue key `/v1/connections` uses, so a client can put a cloud's cost beside its connection. Each row is in its own `BillingCurrency`, and amounts in different currencies are never added together. `complete` says, for each provider with rows in the window, the last day its bill holds within your filters, whatever the window's end: a day after it has no figures yet, which is not the same as costing nothing. An empty window is an answer with no rows. A key narrowed to a group reads the rows of the accounts its group grants, matched on `SubAccountId`, and a group that grants no accounts reads no rows; a group that grants by tag is refused, since the bill has no tag column to narrow it by.
          class CostsRequestBuilderGetQueryParameters
            # `column:value`, repeated, as `filter` takes them, `provider:<key>` included: a row with any of them is left out. A value is read whole, commas included.
            attr_accessor :exclude

            # `column:value`, repeated, with a column `groupBy` takes, or `provider` with a catalogue key such as `provider:azure`, which keeps the rows whose `ProviderName` the key stands for: a row is kept when it has one of the values named for each column. An empty value matches a row that has none. A value is read whole, commas included. A key the catalogue does not have keeps no rows.
            attr_accessor :filter

            # The first day, in UTC.
            attr_accessor :from

            # One row per day, or per calendar month in UTC. A month's `period` is `YYYY-MM`.
            attr_accessor :grain

            # The FOCUS columns to group by, repeated or comma-separated, in the order the rows are sorted by. Without it, one row per period and currency. `BillingCurrency` is on every row whether you name it or not.
            attr_accessor :group_by

            # The most rows. `truncated` says whether more matched.
            attr_accessor :limit

            # The day after the last, in UTC. At most 13 months after `from`.
            attr_accessor :to

            # Maps the query parameters names to their encoded names for the URI template parsing.
            # @param original_name The original query parameter name in the class.
            # @return a string
            def get_query_parameter(original_name)
              raise StandardError, "original_name cannot be null" if original_name.nil?

              case original_name
              when "group_by"
                "groupBy"
              else
                original_name
              end
            end
          end
        end
      end
    end
  end
end
