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
    from ...models.costs import Costs
    from ...models.problem import Problem
    from .get_grain_query_parameter_type import GetGrainQueryParameterType
    from .get_group_by_query_parameter_type import GetGroupByQueryParameterType

class CostsRequestBuilder(BaseRequestBuilder):
    """
    Builds and executes requests for operations under /v1/costs
    """
    def __init__(self,request_adapter: RequestAdapter, path_parameters: Union[str, dict[str, Any]]) -> None:
        """
        Instantiates a new CostsRequestBuilder and sets the default values.
        param path_parameters: The raw url or the url-template parameters for the request.
        param request_adapter: The request adapter to use to execute the requests.
        Returns: None
        """
        super().__init__(request_adapter, "{+baseurl}/v1/costs?from={from}&to={to}{&exclude*,filter*,grain*,groupBy*,limit*}", path_parameters)
    
    async def get(self,request_configuration: Optional[RequestConfiguration[CostsRequestBuilderGetQueryParameters]] = None) -> Optional[Costs]:
        """
        What your clouds billed for a window, by day or by month, grouped by the FOCUS columns you name, every cloud in one answer. It is the bill as it is held, not a view of it: month to date, a share or the week's biggest rise is your own arithmetic over these rows. A row grouped by `ProviderName` also has `provider`, the catalogue key `/v1/connections` uses, so a client can put a cloud's cost beside its connection. Each row is in its own `BillingCurrency`, and amounts in different currencies are never added together. `complete` says, for each provider with rows in the window, the last day its bill holds within your filters, whatever the window's end: a day after it has no figures yet, which is not the same as costing nothing. An empty window is an answer with no rows. A key narrowed to a group reads the rows of the accounts its group grants, matched on `SubAccountId`, and a group that grants no accounts reads no rows; a group that grants by tag is refused, since the bill has no tag column to narrow it by.
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: Optional[Costs]
        """
        request_info = self.to_get_request_information(
            request_configuration
        )
        from ...models.problem import Problem

        error_mapping: dict[str, type[ParsableFactory]] = {
            "400": Problem,
            "401": Problem,
            "403": Problem,
            "429": Problem,
        }
        if not self.request_adapter:
            raise Exception("Http core is null") 
        from ...models.costs import Costs

        return await self.request_adapter.send_async(request_info, Costs, error_mapping)
    
    def to_get_request_information(self,request_configuration: Optional[RequestConfiguration[CostsRequestBuilderGetQueryParameters]] = None) -> RequestInformation:
        """
        What your clouds billed for a window, by day or by month, grouped by the FOCUS columns you name, every cloud in one answer. It is the bill as it is held, not a view of it: month to date, a share or the week's biggest rise is your own arithmetic over these rows. A row grouped by `ProviderName` also has `provider`, the catalogue key `/v1/connections` uses, so a client can put a cloud's cost beside its connection. Each row is in its own `BillingCurrency`, and amounts in different currencies are never added together. `complete` says, for each provider with rows in the window, the last day its bill holds within your filters, whatever the window's end: a day after it has no figures yet, which is not the same as costing nothing. An empty window is an answer with no rows. A key narrowed to a group reads the rows of the accounts its group grants, matched on `SubAccountId`, and a group that grants no accounts reads no rows; a group that grants by tag is refused, since the bill has no tag column to narrow it by.
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: RequestInformation
        """
        request_info = RequestInformation(Method.GET, self.url_template, self.path_parameters)
        request_info.configure(request_configuration)
        request_info.headers.try_add("Accept", "application/json")
        return request_info
    
    def with_url(self,raw_url: str) -> CostsRequestBuilder:
        """
        Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
        param raw_url: The raw URL to use for the request builder.
        Returns: CostsRequestBuilder
        """
        if raw_url is None:
            raise TypeError("raw_url cannot be null.")
        return CostsRequestBuilder(self.request_adapter, raw_url)
    
    @dataclass
    class CostsRequestBuilderGetQueryParameters():
        """
        What your clouds billed for a window, by day or by month, grouped by the FOCUS columns you name, every cloud in one answer. It is the bill as it is held, not a view of it: month to date, a share or the week's biggest rise is your own arithmetic over these rows. A row grouped by `ProviderName` also has `provider`, the catalogue key `/v1/connections` uses, so a client can put a cloud's cost beside its connection. Each row is in its own `BillingCurrency`, and amounts in different currencies are never added together. `complete` says, for each provider with rows in the window, the last day its bill holds within your filters, whatever the window's end: a day after it has no figures yet, which is not the same as costing nothing. An empty window is an answer with no rows. A key narrowed to a group reads the rows of the accounts its group grants, matched on `SubAccountId`, and a group that grants no accounts reads no rows; a group that grants by tag is refused, since the bill has no tag column to narrow it by.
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
            if original_name == "limit":
                return "limit"
            if original_name == "to":
                return "to"
            return original_name
        
        # `column:value`, repeated, as `filter` takes them, `provider:<key>` included: a row with any of them is left out. A value is read whole, commas included.
        exclude: Optional[list[str]] = None

        # `column:value`, repeated, with a column `groupBy` takes, or `provider` with a catalogue key such as `provider:azure`, which keeps the rows whose `ProviderName` the key stands for: a row is kept when it has one of the values named for each column. An empty value matches a row that has none. A value is read whole, commas included. A key the catalogue does not have keeps no rows.
        filter: Optional[list[str]] = None

        # The first day, in UTC.
        from_: Optional[datetime.date] = None

        # One row per day, or per calendar month in UTC. A month's `period` is `YYYY-MM`.
        grain: Optional[GetGrainQueryParameterType] = None

        # The FOCUS columns to group by, repeated or comma-separated, in the order the rows are sorted by. Without it, one row per period and currency. `BillingCurrency` is on every row whether you name it or not.
        group_by: list[GetGroupByQueryParameterType] = field(default_factory=list)

        # The most rows. `truncated` says whether more matched.
        limit: Optional[int] = None

        # The day after the last, in UTC. At most 13 months after `from`.
        to: Optional[datetime.date] = None

    
    @dataclass
    class CostsRequestBuilderGetRequestConfiguration(RequestConfiguration[CostsRequestBuilderGetQueryParameters]):
        """
        Configuration for the request such as headers, query parameters, and middleware options.
        """
        warn("This class is deprecated. Please use the generic RequestConfiguration class generated by the generator.", DeprecationWarning)
    

