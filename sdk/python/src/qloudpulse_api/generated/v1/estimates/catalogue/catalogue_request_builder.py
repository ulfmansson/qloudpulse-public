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
    from ....models.estimate_catalogue import EstimateCatalogue
    from ....models.estimate_catalogue_question import EstimateCatalogueQuestion
    from ....models.problem import Problem

class CatalogueRequestBuilder(BaseRequestBuilder):
    """
    Builds and executes requests for operations under /v1/estimates/catalogue
    """
    def __init__(self,request_adapter: RequestAdapter, path_parameters: Union[str, dict[str, Any]]) -> None:
        """
        Instantiates a new CatalogueRequestBuilder and sets the default values.
        param path_parameters: The raw url or the url-template parameters for the request.
        param request_adapter: The request adapter to use to execute the requests.
        Returns: None
        """
        super().__init__(request_adapter, "{+baseurl}/v1/estimates/catalogue", path_parameters)
    
    async def post(self,body: EstimateCatalogueQuestion, request_configuration: Optional[RequestConfiguration[QueryParameters]] = None) -> Optional[EstimateCatalogue]:
        """
        Name the resource types a preview or a plan found, and get back what the estimates endpoint prices for them and which attributes to send for each. No token: the question holds only type names, and the answer is the same for every company. With `"tool": "terraform"` or `"opentofu"` the types are a plan's, such as `aws_db_instance`, and the answer is in a plan's names. The body is read up to 64 KB and names at most 2,000 types.
        param body: POST /api/report/public/estimates/catalogue: the resource types the client found in a preview or a plan, type names only. Open without a token.
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: Optional[EstimateCatalogue]
        """
        if body is None:
            raise TypeError("body cannot be null.")
        request_info = self.to_post_request_information(
            body, request_configuration
        )
        from ....models.problem import Problem

        error_mapping: dict[str, type[ParsableFactory]] = {
            "400": Problem,
            "413": Problem,
        }
        if not self.request_adapter:
            raise Exception("Http core is null") 
        from ....models.estimate_catalogue import EstimateCatalogue

        return await self.request_adapter.send_async(request_info, EstimateCatalogue, error_mapping)
    
    def to_post_request_information(self,body: EstimateCatalogueQuestion, request_configuration: Optional[RequestConfiguration[QueryParameters]] = None) -> RequestInformation:
        """
        Name the resource types a preview or a plan found, and get back what the estimates endpoint prices for them and which attributes to send for each. No token: the question holds only type names, and the answer is the same for every company. With `"tool": "terraform"` or `"opentofu"` the types are a plan's, such as `aws_db_instance`, and the answer is in a plan's names. The body is read up to 64 KB and names at most 2,000 types.
        param body: POST /api/report/public/estimates/catalogue: the resource types the client found in a preview or a plan, type names only. Open without a token.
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
    
    def with_url(self,raw_url: str) -> CatalogueRequestBuilder:
        """
        Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
        param raw_url: The raw URL to use for the request builder.
        Returns: CatalogueRequestBuilder
        """
        if raw_url is None:
            raise TypeError("raw_url cannot be null.")
        return CatalogueRequestBuilder(self.request_adapter, raw_url)
    
    @dataclass
    class CatalogueRequestBuilderPostRequestConfiguration(RequestConfiguration[QueryParameters]):
        """
        Configuration for the request such as headers, query parameters, and middleware options.
        """
        warn("This class is deprecated. Please use the generic RequestConfiguration class generated by the generator.", DeprecationWarning)
    

