# frozen_string_literal: true

require "microsoft_kiota_abstractions"
require_relative "../../../models/models"

module QloudpulseApi
  module Generated
    module V1
      module Estimates
        module Catalogue
          # Builds and executes requests for operations under #v1#estimates#catalogue
          class CatalogueRequestBuilder < MicrosoftKiotaAbstractions::BaseRequestBuilder
            # Instantiates a new CatalogueRequestBuilder and sets the default values.
            # @param path_parameters Path parameters for the request
            # @param request_adapter The request adapter to use to execute the requests.
            # @return a void
            def initialize(path_parameters, request_adapter)
              super(path_parameters, request_adapter, "{+baseurl}/v1/estimates/catalogue")
            end

            # Name the resource types a preview or a plan found, and get back what the estimates endpoint prices for them and which attributes to send for each. No token: the question holds only type names, and the answer is the same for every company. With `"tool": "terraform"` or `"opentofu"` the types are a plan's, such as `aws_db_instance`, and the answer is in a plan's names. The body is read up to 64 KB and names at most 2,000 types.
            # @param body POST /api/report/public/estimates/catalogue: the resource types the client found in a preview or a plan, type names only. Open without a token.
            # @param request_configuration Configuration for the request such as headers, query parameters, and middleware options.
            # @return a Fiber of estimate_catalogue
            def post(body, request_configuration = nil)
              raise StandardError, "body cannot be null" if body.nil?

              request_info = to_post_request_information(body, request_configuration)
              error_mapping = {}
              error_mapping["400"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
              error_mapping["413"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
              @request_adapter.send_async(request_info, ->(pn) { QloudpulseApi::Generated::Models::EstimateCatalogue.create_from_discriminator_value(pn) }, error_mapping)
            end

            # Name the resource types a preview or a plan found, and get back what the estimates endpoint prices for them and which attributes to send for each. No token: the question holds only type names, and the answer is the same for every company. With `"tool": "terraform"` or `"opentofu"` the types are a plan's, such as `aws_db_instance`, and the answer is in a plan's names. The body is read up to 64 KB and names at most 2,000 types.
            # @param body POST /api/report/public/estimates/catalogue: the resource types the client found in a preview or a plan, type names only. Open without a token.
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
            # @return a catalogue_request_builder
            def with_url(raw_url)
              raise StandardError, "raw_url cannot be null" if raw_url.nil?

              CatalogueRequestBuilder.new(raw_url, @request_adapter)
            end
          end
        end
      end
    end
  end
end
