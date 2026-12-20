# frozen_string_literal: true

require "microsoft_kiota_abstractions"
require_relative "../../models/models"
require_relative "./daily/daily_request_builder"

module QloudpulseApi
  module Generated
    module V1
      module Allocation
        # Builds and executes requests for operations under #v1#allocation
        class AllocationRequestBuilder < MicrosoftKiotaAbstractions::BaseRequestBuilder
          # The daily property
          def daily
            QloudpulseApi::Generated::V1::Allocation::Daily::DailyRequestBuilder.new(@path_parameters, @request_adapter)
          end

          # Instantiates a new AllocationRequestBuilder and sets the default values.
          # @param path_parameters Path parameters for the request
          # @param request_adapter The request adapter to use to execute the requests.
          # @return a void
          def initialize(path_parameters, request_adapter)
            super(path_parameters, request_adapter, "{+baseurl}/v1/allocation{?key*,month*}")
          end

          # The month's showback statement for one of your tag keys (docs/adr/0113): each value's direct cost, its share of each shared cost and its total, and what was left untagged, the same figures as the Allocation page to the cent. `state` says where the month's bill stands (docs/adr/0120): `open` for this month, `preliminary` until AWS has finalized every day of it, then `closed`. This month's figures run to its end on the run rate (`projected`), so they change until it ends. Amounts are decimal strings, never rounded, in `currency`.
          # @param request_configuration Configuration for the request such as headers, query parameters, and middleware options.
          # @return a Fiber of allocation_statement
          def get(request_configuration = nil)
            request_info = to_get_request_information(request_configuration)
            error_mapping = {}
            error_mapping["400"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["401"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["403"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["404"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["422"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["429"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            @request_adapter.send_async(request_info, ->(pn) { QloudpulseApi::Generated::Models::AllocationStatement.create_from_discriminator_value(pn) }, error_mapping)
          end

          # The month's showback statement for one of your tag keys (docs/adr/0113): each value's direct cost, its share of each shared cost and its total, and what was left untagged, the same figures as the Allocation page to the cent. `state` says where the month's bill stands (docs/adr/0120): `open` for this month, `preliminary` until AWS has finalized every day of it, then `closed`. This month's figures run to its end on the run rate (`projected`), so they change until it ends. Amounts are decimal strings, never rounded, in `currency`.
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
          # @return a allocation_request_builder
          def with_url(raw_url)
            raise StandardError, "raw_url cannot be null" if raw_url.nil?

            AllocationRequestBuilder.new(raw_url, @request_adapter)
          end

          # The month's showback statement for one of your tag keys (docs/adr/0113): each value's direct cost, its share of each shared cost and its total, and what was left untagged, the same figures as the Allocation page to the cent. `state` says where the month's bill stands (docs/adr/0120): `open` for this month, `preliminary` until AWS has finalized every day of it, then `closed`. This month's figures run to its end on the run rate (`projected`), so they change until it ends. Amounts are decimal strings, never rounded, in `currency`.
          class AllocationRequestBuilderGetQueryParameters
            # A tag key from `keys`. Without it, `Team` when your bill has it, else the first key.
            attr_accessor :key

            # This month or one of the twelve before it, as `2026-11`. Without it, this month.
            attr_accessor :month
          end
        end
      end
    end
  end
end
