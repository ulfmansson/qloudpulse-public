from __future__ import annotations
import datetime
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
    from ....models.problem import Problem
    from ....models.rows import Rows
    from .get_grain_query_parameter_type import GetGrainQueryParameterType

class WithReportItemRequestBuilder(BaseRequestBuilder):
    """
    Builds and executes requests for operations under /v1/reports/{report}
    """
    def __init__(self,request_adapter: RequestAdapter, path_parameters: Union[str, dict[str, Any]]) -> None:
        """
        Instantiates a new WithReportItemRequestBuilder and sets the default values.
        param path_parameters: The raw url or the url-template parameters for the request.
        param request_adapter: The request adapter to use to execute the requests.
        Returns: None
        """
        super().__init__(request_adapter, "{+baseurl}/v1/reports/{report}?from={from}&to={to}{&exclude*,filter*,grain*,groupBy*,level*,limit*}", path_parameters)
    
    async def get(self,request_configuration: Optional[RequestConfiguration[WithReportItemRequestBuilderGetQueryParameters]] = None) -> Optional[Rows]:
        """
        The rows the report page's CSV download holds, for the window you ask, grouped and filtered as you ask: JSON, or CSV with `Accept: text/csv`. Rows come oldest first, then by their dimensions. A request gives 1,000 rows, or up to 10,000 with `limit`; an answer cut short has `truncated` true (or the `X-Truncated: true` header in CSV). There is no cursor: narrow the window, filter, group by less, or ask for an export. Amounts are decimal strings, never rounded. A key narrowed to one group gets only the rows its group grants, as a member in that group would; a report its group cannot narrow answers 404.
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: Optional[Rows]
        """
        request_info = self.to_get_request_information(
            request_configuration
        )
        from ....models.problem import Problem

        error_mapping: dict[str, type[ParsableFactory]] = {
            "400": Problem,
            "401": Problem,
            "404": Problem,
            "409": Problem,
            "422": Problem,
            "429": Problem,
            "503": Problem,
        }
        if not self.request_adapter:
            raise Exception("Http core is null") 
        from ....models.rows import Rows

        return await self.request_adapter.send_async(request_info, Rows, error_mapping)
    
    def to_get_request_information(self,request_configuration: Optional[RequestConfiguration[WithReportItemRequestBuilderGetQueryParameters]] = None) -> RequestInformation:
        """
        The rows the report page's CSV download holds, for the window you ask, grouped and filtered as you ask: JSON, or CSV with `Accept: text/csv`. Rows come oldest first, then by their dimensions. A request gives 1,000 rows, or up to 10,000 with `limit`; an answer cut short has `truncated` true (or the `X-Truncated: true` header in CSV). There is no cursor: narrow the window, filter, group by less, or ask for an export. Amounts are decimal strings, never rounded. A key narrowed to one group gets only the rows its group grants, as a member in that group would; a report its group cannot narrow answers 404.
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: RequestInformation
        """
        request_info = RequestInformation(Method.GET, self.url_template, self.path_parameters)
        request_info.configure(request_configuration)
        request_info.headers.try_add("Accept", "application/json")
        return request_info
    
    def with_url(self,raw_url: str) -> WithReportItemRequestBuilder:
        """
        Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
        param raw_url: The raw URL to use for the request builder.
        Returns: WithReportItemRequestBuilder
        """
        if raw_url is None:
            raise TypeError("raw_url cannot be null.")
        return WithReportItemRequestBuilder(self.request_adapter, raw_url)
    
    @dataclass
    class WithReportItemRequestBuilderGetQueryParameters():
        """
        The rows the report page's CSV download holds, for the window you ask, grouped and filtered as you ask: JSON, or CSV with `Accept: text/csv`. Rows come oldest first, then by their dimensions. A request gives 1,000 rows, or up to 10,000 with `limit`; an answer cut short has `truncated` true (or the `X-Truncated: true` header in CSV). There is no cursor: narrow the window, filter, group by less, or ask for an export. Amounts are decimal strings, never rounded. A key narrowed to one group gets only the rows its group grants, as a member in that group would; a report its group cannot narrow answers 404.
        """
        def get_query_parameter(self,original_name: str) -> str:
            """
            Maps the query parameters names to their encoded names for the URI template parsing.
            param original_name: The original query parameter name in the class.
            Returns: str
            """
            if original_name is None:
                raise TypeError("original_name cannot be null.")
            if original_name == "from_":
                return "from"
            if original_name == "group_by":
                return "groupBy"
            if original_name == "exclude":
                return "exclude"
            if original_name == "filter":
                return "filter"
            if original_name == "grain":
                return "grain"
            if original_name == "level":
                return "level"
            if original_name == "limit":
                return "limit"
            if original_name == "to":
                return "to"
            return original_name
        
        # `<column>:<value>`: leave out rows with that value. Repeat for more.
        exclude: Optional[list[str]] = None

        # `<column>:<value>`: keep only rows with that value. Repeat for more.
        filter: Optional[list[str]] = None

        # The window's start, inclusive: ISO 8601 with its offset, such as 2026-11-16T00:00:00Z.
        from_: Optional[datetime.datetime] = None

        # How long each row's bucket is.
        grain: Optional[GetGrainQueryParameterType] = None

        # A column to group by, from the report's `dimensions`. Repeat for more than one: `groupBy=service&groupBy=account_name`. Without it, one row per bucket.
        group_by: Optional[list[str]] = None

        # For a savings report: `safe`, `balanced` or `aggressive`. Without it, each environment's own level.
        level: Optional[str] = None

        # The most rows to give, 1 to 10,000.
        limit: Optional[int] = None

        # The window's end, exclusive. After `from`.
        to: Optional[datetime.datetime] = None

    
    @dataclass
    class WithReportItemRequestBuilderGetRequestConfiguration(RequestConfiguration[WithReportItemRequestBuilderGetQueryParameters]):
        """
        Configuration for the request such as headers, query parameters, and middleware options.
        """
        warn("This class is deprecated. Please use the generic RequestConfiguration class generated by the generator.", DeprecationWarning)
    

