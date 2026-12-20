# frozen_string_literal: true

require "microsoft_kiota_abstractions"
require_relative "../../../models/models"
require_relative "../reports"
require_relative "./item"

module QloudpulseApi
  module Generated
    module V1
      module Reports
        module Item
          # Builds and executes requests for operations under #v1#reports#{report}
          class WithReportItemRequestBuilder < MicrosoftKiotaAbstractions::BaseRequestBuilder
            # Instantiates a new WithReportItemRequestBuilder and sets the default values.
            # @param path_parameters Path parameters for the request
            # @param request_adapter The request adapter to use to execute the requests.
            # @return a void
            def initialize(path_parameters, request_adapter)
              super(path_parameters, request_adapter, "{+baseurl}/v1/reports/{report}?from={from}&to={to}{&exclude*,filter*,grain*,groupBy*,level*,limit*}")
            end

            # The rows the report page's CSV download holds, for the window you ask, grouped and filtered as you ask: JSON, or CSV with `Accept: text/csv`. Rows come oldest first, then by their dimensions. A request gives 1,000 rows, or up to 10,000 with `limit`; an answer cut short has `truncated` true (or the `X-Truncated: true` header in CSV). There is no cursor: narrow the window, filter, group by less, or ask for an export. Amounts are decimal strings, never rounded. A key narrowed to one group gets only the rows its group grants, as a member in that group would; a report its group cannot narrow answers 404.
            # @param request_configuration Configuration for the request such as headers, query parameters, and middleware options.
            # @return a Fiber of rows
            def get(request_configuration = nil)
              request_info = to_get_request_information(request_configuration)
              error_mapping = {}
              error_mapping["400"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
              error_mapping["401"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
              error_mapping["404"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
              error_mapping["409"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
              error_mapping["422"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
              error_mapping["429"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
              error_mapping["503"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
              @request_adapter.send_async(request_info, ->(pn) { QloudpulseApi::Generated::Models::Rows.create_from_discriminator_value(pn) }, error_mapping)
            end

            # The rows the report page's CSV download holds, for the window you ask, grouped and filtered as you ask: JSON, or CSV with `Accept: text/csv`. Rows come oldest first, then by their dimensions. A request gives 1,000 rows, or up to 10,000 with `limit`; an answer cut short has `truncated` true (or the `X-Truncated: true` header in CSV). There is no cursor: narrow the window, filter, group by less, or ask for an export. Amounts are decimal strings, never rounded. A key narrowed to one group gets only the rows its group grants, as a member in that group would; a report its group cannot narrow answers 404.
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
            # @return a with_report_item_request_builder
            def with_url(raw_url)
              raise StandardError, "raw_url cannot be null" if raw_url.nil?

              WithReportItemRequestBuilder.new(raw_url, @request_adapter)
            end

            # The rows the report page's CSV download holds, for the window you ask, grouped and filtered as you ask: JSON, or CSV with `Accept: text/csv`. Rows come oldest first, then by their dimensions. A request gives 1,000 rows, or up to 10,000 with `limit`; an answer cut short has `truncated` true (or the `X-Truncated: true` header in CSV). There is no cursor: narrow the window, filter, group by less, or ask for an export. Amounts are decimal strings, never rounded. A key narrowed to one group gets only the rows its group grants, as a member in that group would; a report its group cannot narrow answers 404.
            class WithReportItemRequestBuilderGetQueryParameters
              # `<column>:<value>`: leave out rows with that value. Repeat for more.
              attr_accessor :exclude

              # `<column>:<value>`: keep only rows with that value. Repeat for more.
              attr_accessor :filter

              # The window's start, inclusive: ISO 8601 with its offset, such as 2026-11-16T00:00:00Z.
              attr_accessor :from

              # How long each row's bucket is.
              attr_accessor :grain

              # A column to group by, from the report's `dimensions`. Repeat for more than one: `groupBy=service&groupBy=account_name`. Without it, one row per bucket.
              attr_accessor :group_by

              # For a savings report: `safe`, `balanced` or `aggressive`. Without it, each environment's own level.
              attr_accessor :level

              # The most rows to give, 1 to 10,000.
              attr_accessor :limit

              # The window's end, exclusive. After `from`.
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
end
