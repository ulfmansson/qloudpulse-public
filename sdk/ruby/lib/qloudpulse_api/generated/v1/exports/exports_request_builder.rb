# frozen_string_literal: true

require "microsoft_kiota_abstractions"
require_relative "../../models/models"
require_relative "./exports"
require_relative "./item/exports_item_request_builder"

module QloudpulseApi
  module Generated
    module V1
      module Exports
        # Builds and executes requests for operations under #v1#exports
        class ExportsRequestBuilder < MicrosoftKiotaAbstractions::BaseRequestBuilder
          # Gets an item from the QloudpulseApi.Generated.v1.exports.item collection
          # @param id The export's `id`, from `POST /v1/exports` or `GET /v1/exports`.
          # @return a exports_item_request_builder
          def by_id(id)
            raise StandardError, "id cannot be null" if id.nil?

            url_tpl_params = @path_parameters.clone
            url_tpl_params["id"] = id
            QloudpulseApi::Generated::V1::Exports::Item::ExportsItemRequestBuilder.new(url_tpl_params, @request_adapter)
          end

          # Instantiates a new ExportsRequestBuilder and sets the default values.
          # @param path_parameters Path parameters for the request
          # @param request_adapter The request adapter to use to execute the requests.
          # @return a void
          def initialize(path_parameters, request_adapter)
            super(path_parameters, request_adapter, "{+baseurl}/v1/exports")
          end

          # Your company's last 20 exports, newest first.
          # @param request_configuration Configuration for the request such as headers, query parameters, and middleware options.
          # @return a Fiber of exports_get_response
          def get(request_configuration = nil)
            request_info = to_get_request_information(request_configuration)
            error_mapping = {}
            error_mapping["401"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["403"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["429"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            @request_adapter.send_async(request_info, ->(pn) { QloudpulseApi::Generated::V1::Exports::ExportsGetResponse.create_from_discriminator_value(pn) }, error_mapping)
          end

          # Builds the file in the background and answers 202 at once; poll `GET /v1/exports/{id}` (the `Location`) until it is `ready`, then download `GET /v1/exports/{id}/file`. `focus` is your bill, every cloud in it, as FOCUS 1.0 at day grain, one gzipped CSV; FOCUS columns qloudpulse does not hold (resource, SKU, quantity, pricing, commitment discount) are empty. `everything` is one zip: every report's rows by day, the FOCUS bill, change events, budgets, allocation rules, chargeback statements (each with `estimated`, true for one made before its bill was final) and a README. One export at a time per company; whole months, at most 13; a file is kept 7 days and is at most 50 MB compressed, past which the export fails and says to ask for fewer months. An export holds the whole company's data, so a key narrowed to one group is refused (403) on every export route.
          # @param body The request body
          # @param request_configuration Configuration for the request such as headers, query parameters, and middleware options.
          # @return a Fiber of export
          def post(body, request_configuration = nil)
            raise StandardError, "body cannot be null" if body.nil?

            request_info = to_post_request_information(body, request_configuration)
            error_mapping = {}
            error_mapping["400"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["401"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["403"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["409"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["429"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            @request_adapter.send_async(request_info, ->(pn) { QloudpulseApi::Generated::Models::Export.create_from_discriminator_value(pn) }, error_mapping)
          end

          # Your company's last 20 exports, newest first.
          # @param request_configuration Configuration for the request such as headers, query parameters, and middleware options.
          # @return a request_information
          def to_get_request_information(request_configuration = nil)
            request_info = MicrosoftKiotaAbstractions::RequestInformation.new
            unless request_configuration.nil?
              request_info.add_headers_from_raw_object(request_configuration.headers)
              request_info.add_request_options(request_configuration.options)
            end
            request_info.url_template = @url_template
            request_info.path_parameters = @path_parameters
            request_info.http_method = :GET
            request_info.headers.try_add("Accept", "application/json")
            request_info
          end

          # Builds the file in the background and answers 202 at once; poll `GET /v1/exports/{id}` (the `Location`) until it is `ready`, then download `GET /v1/exports/{id}/file`. `focus` is your bill, every cloud in it, as FOCUS 1.0 at day grain, one gzipped CSV; FOCUS columns qloudpulse does not hold (resource, SKU, quantity, pricing, commitment discount) are empty. `everything` is one zip: every report's rows by day, the FOCUS bill, change events, budgets, allocation rules, chargeback statements (each with `estimated`, true for one made before its bill was final) and a README. One export at a time per company; whole months, at most 13; a file is kept 7 days and is at most 50 MB compressed, past which the export fails and says to ask for fewer months. An export holds the whole company's data, so a key narrowed to one group is refused (403) on every export route.
          # @param body The request body
          # @param request_configuration Configuration for the request such as headers, query parameters, and middleware options.
          # @return a request_information
          def to_post_request_information(body, request_configuration = nil)
            raise StandardError, "body cannot be null" if body.nil?

            request_info = MicrosoftKiotaAbstractions::RequestInformation.new
            unless request_configuration.nil?
              request_info.add_headers_from_raw_object(request_configuration.headers)
              request_info.add_request_options(request_configuration.options)
            end
            request_info.set_content_from_parsable(@request_adapter, "application/json", body)
            request_info.url_template = @url_template
            request_info.path_parameters = @path_parameters
            request_info.http_method = :POST
            request_info.headers.try_add("Accept", "application/json")
            request_info
          end

          # Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
          # @param raw_url The raw URL to use for the request builder.
          # @return a exports_request_builder
          def with_url(raw_url)
            raise StandardError, "raw_url cannot be null" if raw_url.nil?

            ExportsRequestBuilder.new(raw_url, @request_adapter)
          end
        end
      end
    end
  end
end
