# frozen_string_literal: true

require "microsoft_kiota_abstractions"
require_relative "./allocation/allocation_request_builder"
require_relative "./connections/connections_request_builder"
require_relative "./costs/costs_request_builder"
require_relative "./estimates/estimates_request_builder"
require_relative "./events/events_request_builder"
require_relative "./exports/exports_request_builder"
require_relative "./openapi_json/openapi_json_request_builder"
require_relative "./reports/reports_request_builder"

module QloudpulseApi
  module Generated
    module V1
      # Builds and executes requests for operations under #v1
      class V1RequestBuilder < MicrosoftKiotaAbstractions::BaseRequestBuilder
        # The allocation property
        def allocation
          QloudpulseApi::Generated::V1::Allocation::AllocationRequestBuilder.new(@path_parameters, @request_adapter)
        end

        # The connections property
        def connections
          QloudpulseApi::Generated::V1::Connections::ConnectionsRequestBuilder.new(@path_parameters, @request_adapter)
        end

        # The costs property
        def costs
          QloudpulseApi::Generated::V1::Costs::CostsRequestBuilder.new(@path_parameters, @request_adapter)
        end

        # The estimates property
        def estimates
          QloudpulseApi::Generated::V1::Estimates::EstimatesRequestBuilder.new(@path_parameters, @request_adapter)
        end

        # The events property
        def events
          QloudpulseApi::Generated::V1::Events::EventsRequestBuilder.new(@path_parameters, @request_adapter)
        end

        # The exports property
        def exports
          QloudpulseApi::Generated::V1::Exports::ExportsRequestBuilder.new(@path_parameters, @request_adapter)
        end

        # The openapiJson property
        def openapi_json
          QloudpulseApi::Generated::V1::OpenapiJson::OpenapiJsonRequestBuilder.new(@path_parameters, @request_adapter)
        end

        # The reports property
        def reports
          QloudpulseApi::Generated::V1::Reports::ReportsRequestBuilder.new(@path_parameters, @request_adapter)
        end

        # Instantiates a new V1RequestBuilder and sets the default values.
        # @param path_parameters Path parameters for the request
        # @param request_adapter The request adapter to use to execute the requests.
        # @return a void
        def initialize(path_parameters, request_adapter)
          super(path_parameters, request_adapter, "{+baseurl}/v1")
        end
      end
    end
  end
end
