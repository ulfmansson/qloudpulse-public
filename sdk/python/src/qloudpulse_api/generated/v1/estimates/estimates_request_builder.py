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
    from ...models.estimate_request import EstimateRequest
    from ...models.estimate_response import EstimateResponse
    from ...models.problem import Problem
    from .catalogue.catalogue_request_builder import CatalogueRequestBuilder

class EstimatesRequestBuilder(BaseRequestBuilder):
    """
    Builds and executes requests for operations under /v1/estimates
    """
    def __init__(self,request_adapter: RequestAdapter, path_parameters: Union[str, dict[str, Any]]) -> None:
        """
        Instantiates a new EstimatesRequestBuilder and sets the default values.
        param path_parameters: The raw url or the url-template parameters for the request.
        param request_adapter: The request adapter to use to execute the requests.
        Returns: None
        """
        super().__init__(request_adapter, "{+baseurl}/v1/estimates", path_parameters)
    
    async def post(self,body: EstimateRequest, request_configuration: Optional[RequestConfiguration[QueryParameters]] = None) -> Optional[EstimateResponse]:
        """
        What `qloudpulse-stack estimate` sends from a pipeline (docs/adr/0123): the resources a Pulumi preview or a Terraform or OpenTofu plan changes, with the attributes that set their price, and back comes each one's monthly cost before and after. The request is an `EstimateRequest` and the answer an `EstimateResponse`, the same `qloudpulse-stack` sends and reads. Ask `POST /v1/estimates/catalogue` first for which attributes to send. A `qloudpulse-stack` client older than the version the install expects, by its `User-Agent`, is refused with a 400 that says which version to get. The body is read up to 1 MB, and a source may ask for 60 estimates a minute.
        param body: The request body
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: Optional[EstimateResponse]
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
            "413": Problem,
            "429": Problem,
        }
        if not self.request_adapter:
            raise Exception("Http core is null") 
        from ...models.estimate_response import EstimateResponse

        return await self.request_adapter.send_async(request_info, EstimateResponse, error_mapping)
    
    def to_post_request_information(self,body: EstimateRequest, request_configuration: Optional[RequestConfiguration[QueryParameters]] = None) -> RequestInformation:
        """
        What `qloudpulse-stack estimate` sends from a pipeline (docs/adr/0123): the resources a Pulumi preview or a Terraform or OpenTofu plan changes, with the attributes that set their price, and back comes each one's monthly cost before and after. The request is an `EstimateRequest` and the answer an `EstimateResponse`, the same `qloudpulse-stack` sends and reads. Ask `POST /v1/estimates/catalogue` first for which attributes to send. A `qloudpulse-stack` client older than the version the install expects, by its `User-Agent`, is refused with a 400 that says which version to get. The body is read up to 1 MB, and a source may ask for 60 estimates a minute.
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
    
    def with_url(self,raw_url: str) -> EstimatesRequestBuilder:
        """
        Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
        param raw_url: The raw URL to use for the request builder.
        Returns: EstimatesRequestBuilder
        """
        if raw_url is None:
            raise TypeError("raw_url cannot be null.")
        return EstimatesRequestBuilder(self.request_adapter, raw_url)
    
    @property
    def catalogue(self) -> CatalogueRequestBuilder:
        """
        The catalogue property
        """
        from .catalogue.catalogue_request_builder import CatalogueRequestBuilder

        return CatalogueRequestBuilder(self.request_adapter, self.path_parameters)
    
    @dataclass
    class EstimatesRequestBuilderPostRequestConfiguration(RequestConfiguration[QueryParameters]):
        """
        Configuration for the request such as headers, query parameters, and middleware options.
        """
        warn("This class is deprecated. Please use the generic RequestConfiguration class generated by the generator.", DeprecationWarning)
    

