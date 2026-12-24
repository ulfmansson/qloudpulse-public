# frozen_string_literal: true

require "microsoft_kiota_abstractions"
require_relative "../../models/models"
require_relative "./catalogue/catalogue_request_builder"

module QloudpulseApi
  module Generated
    module V1
      module Estimates
        # Builds and executes requests for operations under #v1#estimates
        class EstimatesRequestBuilder < MicrosoftKiotaAbstractions::BaseRequestBuilder
          # The catalogue property
          def catalogue
            QloudpulseApi::Generated::V1::Estimates::Catalogue::CatalogueRequestBuilder.new(@path_parameters, @request_adapter)
          end

          # Instantiates a new EstimatesRequestBuilder and sets the default values.
          # @param path_parameters Path parameters for the request
          # @param request_adapter The request adapter to use to execute the requests.
          # @return a void
          def initialize(path_parameters, request_adapter)
            super(path_parameters, request_adapter, "{+baseurl}/v1/estimates")
          end

          # What `qloudpulse-stack estimate` sends from a pipeline (docs/adr/0123): the resources a Pulumi preview or a Terraform or OpenTofu plan changes, with the attributes that set their price, and back comes each one's monthly cost before and after. The request is an `EstimateRequest` and the answer an `EstimateResponse`, the same `qloudpulse-stack` sends and reads. Ask `POST /v1/estimates/catalogue` first for which attributes to send. A `qloudpulse-stack` client older than the version the install expects, by its `User-Agent`, is refused with a 400 that says which version to get. The body is read up to 1 MB, and a source may ask for 60 estimates a minute.
          # @param body The request body
          # @param request_configuration Configuration for the request such as headers, query parameters, and middleware options.
          # @return a Fiber of estimate_response
          def post(body, request_configuration = nil)
            raise StandardError, "body cannot be null" if body.nil?

            request_info = to_post_request_information(body, request_configuration)
            error_mapping = {}
            error_mapping["400"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["401"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["413"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["429"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            @request_adapter.send_async(request_info, ->(pn) { QloudpulseApi::Generated::Models::EstimateResponse.create_from_discriminator_value(pn) }, error_mapping)
          end

          # What `qloudpulse-stack estimate` sends from a pipeline (docs/adr/0123): the resources a Pulumi preview or a Terraform or OpenTofu plan changes, with the attributes that set their price, and back comes each one's monthly cost before and after. The request is an `EstimateRequest` and the answer an `EstimateResponse`, the same `qloudpulse-stack` sends and reads. Ask `POST /v1/estimates/catalogue` first for which attributes to send. A `qloudpulse-stack` client older than the version the install expects, by its `User-Agent`, is refused with a 400 that says which version to get. The body is read up to 1 MB, and a source may ask for 60 estimates a minute.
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
          # @return a estimates_request_builder
          def with_url(raw_url)
            raise StandardError, "raw_url cannot be null" if raw_url.nil?

            EstimatesRequestBuilder.new(raw_url, @request_adapter)
          end
        end
      end
    end
  end
end
