# frozen_string_literal: true

require "microsoft_kiota_abstractions"
require_relative "../connections"
require_relative "./item/with_ref_item_request_builder"

module QloudpulseApi
  module Generated
    module V1
      module Connections
        module Item
          # Builds and executes requests for operations under #v1#connections#{provider}
          class WithProviderItemRequestBuilder < MicrosoftKiotaAbstractions::BaseRequestBuilder
            # Gets an item from the QloudpulseApi.Generated.v1.connections.item.item collection
            # @param ref The connection's `ref`, as `/v1/connections` gives it: an AWS account id, a cluster's name, a connection's id.
            # @return a with_ref_item_request_builder
            def by_ref(ref)
              raise StandardError, "ref cannot be null" if ref.nil?

              url_tpl_params = @path_parameters.clone
              url_tpl_params["ref"] = ref
              QloudpulseApi::Generated::V1::Connections::Item::Item::WithRefItemRequestBuilder.new(url_tpl_params, @request_adapter)
            end

            # Instantiates a new WithProviderItemRequestBuilder and sets the default values.
            # @param path_parameters Path parameters for the request
            # @param request_adapter The request adapter to use to execute the requests.
            # @return a void
            def initialize(path_parameters, request_adapter)
              super(path_parameters, request_adapter, "{+baseurl}/v1/connections/{provider}")
            end
          end
        end
      end
    end
  end
end
