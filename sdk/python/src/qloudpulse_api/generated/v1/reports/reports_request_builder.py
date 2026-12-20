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
    from .item.with_report_item_request_builder import WithReportItemRequestBuilder
    from .reports_get_response import ReportsGetResponse

class ReportsRequestBuilder(BaseRequestBuilder):
    """
    Builds and executes requests for operations under /v1/reports
    """
    def __init__(self,request_adapter: RequestAdapter, path_parameters: Union[str, dict[str, Any]]) -> None:
        """
        Instantiates a new ReportsRequestBuilder and sets the default values.
        param path_parameters: The raw url or the url-template parameters for the request.
        param request_adapter: The request adapter to use to execute the requests.
        Returns: None
        """
        super().__init__(request_adapter, "{+baseurl}/v1/reports", path_parameters)
    
    def by_report(self,report: str) -> WithReportItemRequestBuilder:
        """
        Gets an item from the qloudpulse_api.generated.v1.reports.item collection
        param report: A report's `id`, from `GET /v1/reports`.
        Returns: WithReportItemRequestBuilder
        """
        if report is None:
            raise TypeError("report cannot be null.")
        from .item.with_report_item_request_builder import WithReportItemRequestBuilder

        url_tpl_params = get_path_parameters(self.path_parameters)
        url_tpl_params["report"] = report
        return WithReportItemRequestBuilder(self.request_adapter, url_tpl_params)
    
    async def get(self,request_configuration: Optional[RequestConfiguration[QueryParameters]] = None) -> Optional[ReportsGetResponse]:
        """
        Every report your company can read, as the app lists them, with what each can be grouped by and what it holds. A key that reads everything lists every report; a key narrowed to one group lists only those its group's grants can narrow, as a member in that group sees them. Use a report's `id` with `GET /v1/reports/{report}`.
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: Optional[ReportsGetResponse]
        """
        request_info = self.to_get_request_information(
            request_configuration
        )
        from ...models.problem import Problem

        error_mapping: dict[str, type[ParsableFactory]] = {
            "401": Problem,
            "429": Problem,
        }
        if not self.request_adapter:
            raise Exception("Http core is null") 
        from .reports_get_response import ReportsGetResponse

        return await self.request_adapter.send_async(request_info, ReportsGetResponse, error_mapping)
    
    def to_get_request_information(self,request_configuration: Optional[RequestConfiguration[QueryParameters]] = None) -> RequestInformation:
        """
        Every report your company can read, as the app lists them, with what each can be grouped by and what it holds. A key that reads everything lists every report; a key narrowed to one group lists only those its group's grants can narrow, as a member in that group sees them. Use a report's `id` with `GET /v1/reports/{report}`.
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: RequestInformation
        """
        request_info = RequestInformation(Method.GET, self.url_template, self.path_parameters)
        request_info.configure(request_configuration)
        request_info.headers.try_add("Accept", "application/json")
        return request_info
    
    def with_url(self,raw_url: str) -> ReportsRequestBuilder:
        """
        Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
        param raw_url: The raw URL to use for the request builder.
        Returns: ReportsRequestBuilder
        """
        if raw_url is None:
            raise TypeError("raw_url cannot be null.")
        return ReportsRequestBuilder(self.request_adapter, raw_url)
    
    @dataclass
    class ReportsRequestBuilderGetRequestConfiguration(RequestConfiguration[QueryParameters]):
        """
        Configuration for the request such as headers, query parameters, and middleware options.
        """
        warn("This class is deprecated. Please use the generic RequestConfiguration class generated by the generator.", DeprecationWarning)
    

