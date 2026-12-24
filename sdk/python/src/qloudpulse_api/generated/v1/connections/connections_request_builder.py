from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.base_request_builder import BaseRequestBuilder
from kiota_abstractions.base_request_configuration import RequestConfiguration
from kiota_abstractions.default_query_parameters import QueryParameters
from kiota_abstractions.get_path_parameters import get_path_parameters
from kiota_abstractions.method import Method
from kiota_abstractions.request_adapter import RequestAdapter
from kiota_abstractions.request_information import RequestInformation
from kiota_abstractions.request_option import RequestOption
from kiota_abstractions.serialization import Parsable, ParsableFactory
from typing import Any, Optional, TYPE_CHECKING, Union
from warnings import warn

if TYPE_CHECKING:
    from ...models.problem import Problem
    from .connections_get_response import ConnectionsGetResponse
    from .item.with_provider_item_request_builder import WithProviderItemRequestBuilder

class ConnectionsRequestBuilder(BaseRequestBuilder):
    """
    Builds and executes requests for operations under /v1/connections
    """
    def __init__(self,request_adapter: RequestAdapter, path_parameters: Union[str, dict[str, Any]]) -> None:
        """
        Instantiates a new ConnectionsRequestBuilder and sets the default values.
        param path_parameters: The raw url or the url-template parameters for the request.
        param request_adapter: The request adapter to use to execute the requests.
        Returns: None
        """
        super().__init__(request_adapter, "{+baseurl}/v1/connections", path_parameters)
    
    def by_provider(self,provider: str) -> WithProviderItemRequestBuilder:
        """
        Gets an item from the qloudpulse_api.generated.v1.connections.item collection
        param provider: The provider's key, as `/v1/connections` gives it.
        Returns: WithProviderItemRequestBuilder
        """
        if provider is None:
            raise TypeError("provider cannot be null.")
        from .item.with_provider_item_request_builder import WithProviderItemRequestBuilder

        url_tpl_params = get_path_parameters(self.path_parameters)
        url_tpl_params["provider"] = provider
        return WithProviderItemRequestBuilder(self.request_adapter, url_tpl_params)
    
    async def get(self,request_configuration: Optional[RequestConfiguration[QueryParameters]] = None) -> Optional[ConnectionsGetResponse]:
        """
        Every connection of your company with how it is doing, as Clouds and services shows it (docs/adr/2026-12-19-a-companys-connections-are-read-through-v1-connections.md): AWS accounts first, then clusters, then the rest, each by name. What a company connected is no secret from its own people, so any key reads it, one narrowed to a group too. Names, account ids and cluster names only: never a key, a role or a token.
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: Optional[ConnectionsGetResponse]
        """
        request_info = self.to_get_request_information(
            request_configuration
        )
        from ...models.problem import Problem

        error_mapping: dict[str, type[ParsableFactory]] = {
            "401": Problem,
            "404": Problem,
            "429": Problem,
            "503": Problem,
        }
        if not self.request_adapter:
            raise Exception("Http core is null") 
        from .connections_get_response import ConnectionsGetResponse

        return await self.request_adapter.send_async(request_info, ConnectionsGetResponse, error_mapping)
    
    def to_get_request_information(self,request_configuration: Optional[RequestConfiguration[QueryParameters]] = None) -> RequestInformation:
        """
        Every connection of your company with how it is doing, as Clouds and services shows it (docs/adr/2026-12-19-a-companys-connections-are-read-through-v1-connections.md): AWS accounts first, then clusters, then the rest, each by name. What a company connected is no secret from its own people, so any key reads it, one narrowed to a group too. Names, account ids and cluster names only: never a key, a role or a token.
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: RequestInformation
        """
        request_info = RequestInformation(Method.GET, self.url_template, self.path_parameters)
        request_info.configure(request_configuration)
        request_info.headers.try_add("Accept", "application/json")
        return request_info
    
    def with_url(self,raw_url: str) -> ConnectionsRequestBuilder:
        """
        Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
        param raw_url: The raw URL to use for the request builder.
        Returns: ConnectionsRequestBuilder
        """
        if raw_url is None:
            raise TypeError("raw_url cannot be null.")
        return ConnectionsRequestBuilder(self.request_adapter, raw_url)
    
    @dataclass
    class ConnectionsRequestBuilderGetRequestConfiguration(RequestConfiguration[QueryParameters]):
        """
        Configuration for the request such as headers, query parameters, and middleware options.
        """
        warn("This class is deprecated. Please use the generic RequestConfiguration class generated by the generator.", DeprecationWarning)
    

