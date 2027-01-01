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
from uuid import UUID
from warnings import warn

if TYPE_CHECKING:
    from ...models.export import Export
    from ...models.problem import Problem
    from .exports_get_response import ExportsGetResponse
    from .exports_post_request_body import ExportsPostRequestBody
    from .item.exports_item_request_builder import ExportsItemRequestBuilder

class ExportsRequestBuilder(BaseRequestBuilder):
    """
    Builds and executes requests for operations under /v1/exports
    """
    def __init__(self,request_adapter: RequestAdapter, path_parameters: Union[str, dict[str, Any]]) -> None:
        """
        Instantiates a new ExportsRequestBuilder and sets the default values.
        param path_parameters: The raw url or the url-template parameters for the request.
        param request_adapter: The request adapter to use to execute the requests.
        Returns: None
        """
        super().__init__(request_adapter, "{+baseurl}/v1/exports", path_parameters)
    
    def by_id(self,id: UUID) -> ExportsItemRequestBuilder:
        """
        Gets an item from the qloudpulse_api.generated.v1.exports.item collection
        param id: The export's `id`, from `POST /v1/exports` or `GET /v1/exports`.
        Returns: ExportsItemRequestBuilder
        """
        if id is None:
            raise TypeError("id cannot be null.")
        from .item.exports_item_request_builder import ExportsItemRequestBuilder

        url_tpl_params = get_path_parameters(self.path_parameters)
        url_tpl_params["id"] = id
        return ExportsItemRequestBuilder(self.request_adapter, url_tpl_params)
    
    async def get(self,request_configuration: Optional[RequestConfiguration[QueryParameters]] = None) -> Optional[ExportsGetResponse]:
        """
        Your company's last 20 exports, newest first.
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: Optional[ExportsGetResponse]
        """
        request_info = self.to_get_request_information(
            request_configuration
        )
        from ...models.problem import Problem

        error_mapping: dict[str, type[ParsableFactory]] = {
            "401": Problem,
            "403": Problem,
            "429": Problem,
        }
        if not self.request_adapter:
            raise Exception("Http core is null") 
        from .exports_get_response import ExportsGetResponse

        return await self.request_adapter.send_async(request_info, ExportsGetResponse, error_mapping)
    
    async def post(self,body: ExportsPostRequestBody, request_configuration: Optional[RequestConfiguration[QueryParameters]] = None) -> Optional[Export]:
        """
        Builds the file in the background and answers 202 at once; poll `GET /v1/exports/{id}` (the `Location`) until it is `ready`, then download `GET /v1/exports/{id}/file`. `focus` is your bill, every cloud in it, as FOCUS 1.0 at day grain, one gzipped CSV; FOCUS columns qloudpulse does not hold (resource, SKU, quantity, pricing, commitment discount) are empty. `everything` is one zip: every report's rows by day, the FOCUS bill, change events, budgets, allocation rules, chargeback statements (each with `estimated`, true for one made before its bill was final) and a README. One export at a time per company; whole months, at most 13; a file is kept 7 days and is at most 50 MB compressed, past which the export fails and says to ask for fewer months. An export holds the whole company's data, so a key narrowed to one group is refused (403) on every export route.
        param body: The request body
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: Optional[Export]
        """
        if body is None:
            raise TypeError("body cannot be null.")
        request_info = self.to_post_request_information(
            body, request_configuration
        )
        from ...models.problem import Problem

        error_mapping: dict[str, type[ParsableFactory]] = {
            "400": Problem,
            "401": Problem,
            "403": Problem,
            "409": Problem,
            "429": Problem,
        }
        if not self.request_adapter:
            raise Exception("Http core is null") 
        from ...models.export import Export

        return await self.request_adapter.send_async(request_info, Export, error_mapping)
    
    def to_get_request_information(self,request_configuration: Optional[RequestConfiguration[QueryParameters]] = None) -> RequestInformation:
        """
        Your company's last 20 exports, newest first.
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: RequestInformation
        """
        request_info = RequestInformation(Method.GET, self.url_template, self.path_parameters)
        request_info.configure(request_configuration)
        request_info.headers.try_add("Accept", "application/json")
        return request_info
    
    def to_post_request_information(self,body: ExportsPostRequestBody, request_configuration: Optional[RequestConfiguration[QueryParameters]] = None) -> RequestInformation:
        """
        Builds the file in the background and answers 202 at once; poll `GET /v1/exports/{id}` (the `Location`) until it is `ready`, then download `GET /v1/exports/{id}/file`. `focus` is your bill, every cloud in it, as FOCUS 1.0 at day grain, one gzipped CSV; FOCUS columns qloudpulse does not hold (resource, SKU, quantity, pricing, commitment discount) are empty. `everything` is one zip: every report's rows by day, the FOCUS bill, change events, budgets, allocation rules, chargeback statements (each with `estimated`, true for one made before its bill was final) and a README. One export at a time per company; whole months, at most 13; a file is kept 7 days and is at most 50 MB compressed, past which the export fails and says to ask for fewer months. An export holds the whole company's data, so a key narrowed to one group is refused (403) on every export route.
        param body: The request body
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: RequestInformation
        """
        if body is None:
            raise TypeError("body cannot be null.")
        request_info = RequestInformation(Method.POST, self.url_template, self.path_parameters)
        request_info.configure(request_configuration)
        request_info.headers.try_add("Accept", "application/json")
        request_info.set_content_from_parsable(self.request_adapter, "application/json", body)
        return request_info
    
    def with_url(self,raw_url: str) -> ExportsRequestBuilder:
        """
        Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
        param raw_url: The raw URL to use for the request builder.
        Returns: ExportsRequestBuilder
        """
        if raw_url is None:
            raise TypeError("raw_url cannot be null.")
        return ExportsRequestBuilder(self.request_adapter, raw_url)
    
    @dataclass
    class ExportsRequestBuilderGetRequestConfiguration(RequestConfiguration[QueryParameters]):
        """
        Configuration for the request such as headers, query parameters, and middleware options.
        """
        warn("This class is deprecated. Please use the generic RequestConfiguration class generated by the generator.", DeprecationWarning)
    
    @dataclass
    class ExportsRequestBuilderPostRequestConfiguration(RequestConfiguration[QueryParameters]):
        """
        Configuration for the request such as headers, query parameters, and middleware options.
        """
        warn("This class is deprecated. Please use the generic RequestConfiguration class generated by the generator.", DeprecationWarning)
    

