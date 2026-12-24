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
    from ...models.ingested import Ingested
    from ...models.problem import Problem
    from .events_post_request_body import EventsPostRequestBody
    from .ingested400_error import Ingested400Error

class EventsRequestBuilder(BaseRequestBuilder):
    """
    Builds and executes requests for operations under /v1/events
    """
    def __init__(self,request_adapter: RequestAdapter, path_parameters: Union[str, dict[str, Any]]) -> None:
        """
        Instantiates a new EventsRequestBuilder and sets the default values.
        param path_parameters: The raw url or the url-template parameters for the request.
        param request_adapter: The request adapter to use to execute the requests.
        Returns: None
        """
        super().__init__(request_adapter, "{+baseurl}/v1/events", path_parameters)
    
    async def post(self,body: EventsPostRequestBody, request_configuration: Optional[RequestConfiguration[QueryParameters]] = None) -> Optional[Ingested]:
        """
        Marks one change on your cost charts, or up to 100 sent together as `{"events": [...]}`. A batch is taken whole or not at all: when one event is refused, nothing is taken and the 400 says which and why, so a retry after fixing it adds nothing twice. An event with the same `id` as one already taken replaces it (docs/adr/0117). The body is read up to 1 MB, and a source may send 600 events a minute.
        param body: The request body
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: Optional[Ingested]
        """
        if body is None:
            raise TypeError("body cannot be null.")
        request_info = self.to_post_request_information(
            body, request_configuration
        )
        from ...models.problem import Problem
        from .ingested400_error import Ingested400Error

        error_mapping: dict[str, type[ParsableFactory]] = {
            "400": Ingested400Error,
            "401": Problem,
            "413": Problem,
            "429": Problem,
        }
        if not self.request_adapter:
            raise Exception("Http core is null") 
        from ...models.ingested import Ingested

        return await self.request_adapter.send_async(request_info, Ingested, error_mapping)
    
    def to_post_request_information(self,body: EventsPostRequestBody, request_configuration: Optional[RequestConfiguration[QueryParameters]] = None) -> RequestInformation:
        """
        Marks one change on your cost charts, or up to 100 sent together as `{"events": [...]}`. A batch is taken whole or not at all: when one event is refused, nothing is taken and the 400 says which and why, so a retry after fixing it adds nothing twice. An event with the same `id` as one already taken replaces it (docs/adr/0117). The body is read up to 1 MB, and a source may send 600 events a minute.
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
    
    def with_url(self,raw_url: str) -> EventsRequestBuilder:
        """
        Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
        param raw_url: The raw URL to use for the request builder.
        Returns: EventsRequestBuilder
        """
        if raw_url is None:
            raise TypeError("raw_url cannot be null.")
        return EventsRequestBuilder(self.request_adapter, raw_url)
    
    @dataclass
    class EventsRequestBuilderPostRequestConfiguration(RequestConfiguration[QueryParameters]):
        """
        Configuration for the request such as headers, query parameters, and middleware options.
        """
        warn("This class is deprecated. Please use the generic RequestConfiguration class generated by the generator.", DeprecationWarning)
    

