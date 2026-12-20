# frozen_string_literal: true

require "microsoft_kiota_abstractions"
require "stringio"
require_relative "../../../../models/models"
require_relative "../../exports"

module QloudpulseApi
  module Generated
    module V1
      module Exports
        module Item
          module File
            # Builds and executes requests for operations under #v1#exports#{id}#file
            class FileRequestBuilder < MicrosoftKiotaAbstractions::BaseRequestBuilder
              # Instantiates a new FileRequestBuilder and sets the default values.
              # @param path_parameters Path parameters for the request
              # @param request_adapter The request adapter to use to execute the requests.
              # @return a void
              def initialize(path_parameters, request_adapter)
                super(path_parameters, request_adapter, "{+baseurl}/v1/exports/{id}/file")
              end

              # The file of a `ready` export, with the same key, as an attachment: `application/gzip` for `focus`, `application/zip` for `everything`. Save it under the name in `Content-Disposition`.
              # @param request_configuration Configuration for the request such as headers, query parameters, and middleware options.
              # @return a Fiber of string_i_o
              def get(request_configuration = nil)
                request_info = to_get_request_information(request_configuration)
                error_mapping = {}
                error_mapping["401"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
                error_mapping["403"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
                error_mapping["404"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
                error_mapping["409"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
                error_mapping["429"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
                @request_adapter.send_primitive_async(request_info, StringIO, error_mapping)
              end

              # The file of a `ready` export, with the same key, as an attachment: `application/gzip` for `focus`, `application/zip` for `everything`. Save it under the name in `Content-Disposition`.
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
                request_info.headers.try_add("Accept", "application/gzip, application/zip, application/problem+json")
                request_info
              end

              # Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
              # @param raw_url The raw URL to use for the request builder.
              # @return a file_request_builder
              def with_url(raw_url)
                raise StandardError, "raw_url cannot be null" if raw_url.nil?

                FileRequestBuilder.new(raw_url, @request_adapter)
              end
            end
          end
        end
      end
    end
  end
end
