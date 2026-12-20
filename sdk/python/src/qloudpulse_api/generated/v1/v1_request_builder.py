from __future__ import annotations
from collections.abc import Callable
from kiota_abstractions.base_request_builder import BaseRequestBuilder
from kiota_abstractions.get_path_parameters import get_path_parameters
from kiota_abstractions.request_adapter import RequestAdapter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .allocation.allocation_request_builder import AllocationRequestBuilder
    from .connections.connections_request_builder import ConnectionsRequestBuilder
    from .costs.costs_request_builder import CostsRequestBuilder
    from .estimates.estimates_request_builder import EstimatesRequestBuilder
    from .events.events_request_builder import EventsRequestBuilder
    from .exports.exports_request_builder import ExportsRequestBuilder
    from .openapi_json.openapi_json_request_builder import OpenapiJsonRequestBuilder
    from .reports.reports_request_builder import ReportsRequestBuilder

class V1RequestBuilder(BaseRequestBuilder):
    """
    Builds and executes requests for operations under /v1
    """
    def __init__(self,request_adapter: RequestAdapter, path_parameters: Union[str, dict[str, Any]]) -> None:
        """
        Instantiates a new V1RequestBuilder and sets the default values.
        param path_parameters: The raw url or the url-template parameters for the request.
        param request_adapter: The request adapter to use to execute the requests.
        Returns: None
        """
        super().__init__(request_adapter, "{+baseurl}/v1", path_parameters)
    
    @property
    def allocation(self) -> AllocationRequestBuilder:
        """
        The allocation property
        """
        from .allocation.allocation_request_builder import AllocationRequestBuilder

        return AllocationRequestBuilder(self.request_adapter, self.path_parameters)
    
    @property
    def connections(self) -> ConnectionsRequestBuilder:
        """
        The connections property
        """
        from .connections.connections_request_builder import ConnectionsRequestBuilder

        return ConnectionsRequestBuilder(self.request_adapter, self.path_parameters)
    
    @property
    def costs(self) -> CostsRequestBuilder:
        """
        The costs property
        """
        from .costs.costs_request_builder import CostsRequestBuilder

        return CostsRequestBuilder(self.request_adapter, self.path_parameters)
    
    @property
    def estimates(self) -> EstimatesRequestBuilder:
        """
        The estimates property
        """
        from .estimates.estimates_request_builder import EstimatesRequestBuilder

        return EstimatesRequestBuilder(self.request_adapter, self.path_parameters)
    
    @property
    def events(self) -> EventsRequestBuilder:
        """
        The events property
        """
        from .events.events_request_builder import EventsRequestBuilder

        return EventsRequestBuilder(self.request_adapter, self.path_parameters)
    
    @property
    def exports(self) -> ExportsRequestBuilder:
        """
        The exports property
        """
        from .exports.exports_request_builder import ExportsRequestBuilder

        return ExportsRequestBuilder(self.request_adapter, self.path_parameters)
    
    @property
    def openapi_json(self) -> OpenapiJsonRequestBuilder:
        """
        The openapiJson property
        """
        from .openapi_json.openapi_json_request_builder import OpenapiJsonRequestBuilder

        return OpenapiJsonRequestBuilder(self.request_adapter, self.path_parameters)
    
    @property
    def reports(self) -> ReportsRequestBuilder:
        """
        The reports property
        """
        from .reports.reports_request_builder import ReportsRequestBuilder

        return ReportsRequestBuilder(self.request_adapter, self.path_parameters)
    

