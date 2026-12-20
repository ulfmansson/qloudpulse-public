# frozen_string_literal: true

require "microsoft_kiota_abstractions"
require_relative "../../models/models"
require_relative "./connections"
require_relative "./item/with_provider_item_request_builder"

module QloudpulseApi
  module Generated
    module V1
      module Connections
        # Builds and executes requests for operations under #v1#connections
        class ConnectionsRequestBuilder < MicrosoftKiotaAbstractions::BaseRequestBuilder
          # Gets an item from the QloudpulseApi.Generated.v1.connections.item collection
          # @param provider The provider's key, as `/v1/connections` gives it.
          # @return a with_provider_item_request_builder
          def by_provider(provider)
            raise StandardError, "provider cannot be null" if provider.nil?

            url_tpl_params = @path_parameters.clone
            url_tpl_params["provider"] = provider
            QloudpulseApi::Generated::V1::Connections::Item::WithProviderItemRequestBuilder.new(url_tpl_params, @request_adapter)
          end

          # Instantiates a new ConnectionsRequestBuilder and sets the default values.
          # @param path_parameters Path parameters for the request
          # @param request_adapter The request adapter to use to execute the requests.
          # @return a void
          def initialize(path_parameters, request_adapter)
            super(path_parameters, request_adapter, "{+baseurl}/v1/connections")
          end

          # Every connection of your company with how it is doing, as Clouds and services shows it (docs/adr/2026-12-19-a-companys-connections-are-read-through-v1-connections.md): AWS accounts first, then clusters, then the rest, each by name. What a company connected is no secret from its own people, so any key reads it, one narrowed to a group too. Names, account ids and cluster names only: never a key, a role or a token.
          # @param request_configuration Configuration for the request such as headers, query parameters, and middleware options.
          # @return a Fiber of connections_get_response
          def get(request_configuration = nil)
            request_info = to_get_request_information(request_configuration)
            error_mapping = {}
            error_mapping["401"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["404"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["429"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            error_mapping["503"] = ->(pn) { QloudpulseApi::Generated::Models::Problem.create_from_discriminator_value(pn) }
            @request_adapter.send_async(request_info, ->(pn) { QloudpulseApi::Generated::V1::Connections::ConnectionsGetResponse.create_from_discriminator_value(pn) }, error_mapping)
          end

          # Every connection of your company with how it is doing, as Clouds and services shows it (docs/adr/2026-12-19-a-companys-connections-are-read-through-v1-connections.md): AWS accounts first, then clusters, then the rest, each by name. What a company connected is no secret from its own people, so any key reads it, one narrowed to a group too. Names, account ids and cluster names only: never a key, a role or a token.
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

          # Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
          # @param raw_url The raw URL to use for the request builder.
          # @return a connections_request_builder
          def with_url(raw_url)
            raise StandardError, "raw_url cannot be null" if raw_url.nil?

            ConnectionsRequestBuilder.new(raw_url, @request_adapter)
          end
        end
      end
    end
  end
end
