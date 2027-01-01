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
    from ....models.allocation_daily import AllocationDaily
    from ....models.problem import Problem

class DailyRequestBuilder(BaseRequestBuilder):
    """
    Builds and executes requests for operations under /v1/allocation/daily
    """
    def __init__(self,request_adapter: RequestAdapter, path_parameters: Union[str, dict[str, Any]]) -> None:
        """
        Instantiates a new DailyRequestBuilder and sets the default values.
        param path_parameters: The raw url or the url-template parameters for the request.
        param request_adapter: The request adapter to use to execute the requests.
        Returns: None
        """
        super().__init__(request_adapter, "{+baseurl}/v1/allocation/daily?from={from}&to={to}&value={value}{&cloud*,key*}", path_parameters)
    
    async def get(self,request_configuration: Optional[RequestConfiguration[DailyRequestBuilderGetQueryParameters]] = None) -> Optional[AllocationDaily]:
        """
        What one value of a tag key cost each day: its direct cost, its share of the key's shared costs and their sum, for a portal such as Backstage that draws days. A month's shares are the statement's (`GET /v1/allocation`), laid over the days the shared cost ran: a day's share is the value's fraction of the shared cost's month times what the shared cost took that day. A value's days in a month add up to its share in the statement exactly when the window holds the whole month. What rounding leaves over is on the last day of the month the report holds, so a window that ends mid-month can fall a few millionths short. This month's fractions are the projection's, so a past day of this month can change until the month ends. Each day the report holds is there, with zeros on a day the value had nothing, and `billStatus` says whether its figures can still change: the last complete day is the last that is not `run-rate`. With `cloud`, a day is `final` only when every one of the clouds asked for says so, `run-rate` when one of them has an estimate for it, and null when one of them does not say.
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: Optional[AllocationDaily]
        """
        request_info = self.to_get_request_information(
            request_configuration
        )
        from ....models.problem import Problem

        error_mapping: dict[str, type[ParsableFactory]] = {
            "400": Problem,
            "401": Problem,
            "403": Problem,
            "404": Problem,
            "422": Problem,
            "429": Problem,
        }
        if not self.request_adapter:
            raise Exception("Http core is null") 
        from ....models.allocation_daily import AllocationDaily

        return await self.request_adapter.send_async(request_info, AllocationDaily, error_mapping)
    
    def to_get_request_information(self,request_configuration: Optional[RequestConfiguration[DailyRequestBuilderGetQueryParameters]] = None) -> RequestInformation:
        """
        What one value of a tag key cost each day: its direct cost, its share of the key's shared costs and their sum, for a portal such as Backstage that draws days. A month's shares are the statement's (`GET /v1/allocation`), laid over the days the shared cost ran: a day's share is the value's fraction of the shared cost's month times what the shared cost took that day. A value's days in a month add up to its share in the statement exactly when the window holds the whole month. What rounding leaves over is on the last day of the month the report holds, so a window that ends mid-month can fall a few millionths short. This month's fractions are the projection's, so a past day of this month can change until the month ends. Each day the report holds is there, with zeros on a day the value had nothing, and `billStatus` says whether its figures can still change: the last complete day is the last that is not `run-rate`. With `cloud`, a day is `final` only when every one of the clouds asked for says so, `run-rate` when one of them has an estimate for it, and null when one of them does not say.
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: RequestInformation
        """
        request_info = RequestInformation(Method.GET, self.url_template, self.path_parameters)
        request_info.configure(request_configuration)
        request_info.headers.try_add("Accept", "application/json")
        return request_info
    
    def with_url(self,raw_url: str) -> DailyRequestBuilder:
        """
        Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
        param raw_url: The raw URL to use for the request builder.
        Returns: DailyRequestBuilder
        """
        if raw_url is None:
            raise TypeError("raw_url cannot be null.")
        return DailyRequestBuilder(self.request_adapter, raw_url)
    
    @dataclass
    class DailyRequestBuilderGetQueryParameters():
        """
        What one value of a tag key cost each day: its direct cost, its share of the key's shared costs and their sum, for a portal such as Backstage that draws days. A month's shares are the statement's (`GET /v1/allocation`), laid over the days the shared cost ran: a day's share is the value's fraction of the shared cost's month times what the shared cost took that day. A value's days in a month add up to its share in the statement exactly when the window holds the whole month. What rounding leaves over is on the last day of the month the report holds, so a window that ends mid-month can fall a few millionths short. This month's fractions are the projection's, so a past day of this month can change until the month ends. Each day the report holds is there, with zeros on a day the value had nothing, and `billStatus` says whether its figures can still change: the last complete day is the last that is not `run-rate`. With `cloud`, a day is `final` only when every one of the clouds asked for says so, `run-rate` when one of them has an estimate for it, and null when one of them does not say.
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
            if original_name == "cloud":
                return "cloud"
            if original_name == "key":
                return "key"
            if original_name == "to":
                return "to"
            if original_name == "value":
                return "value"
            return original_name
        
        # `all` for every cloud's cost, or one cloud's key, such as `azure`. Without it, AWS's alone, as before this parameter was added. A cloud from an uploaded bill that `/v1/connections` has no key for is counted in `all` only. In work: cost from clouds other than AWS is not read here yet. Until it is, `all` gives AWS's figures alone, and another cloud's key gives no cost.
        cloud: Optional[str] = None

        # The first day, in UTC.
        from_: Optional[datetime.date] = None

        # A tag key. Without it, `Team` when your bill has it, else the first key.
        key: Optional[str] = None

        # The day after the last, in UTC. The window lies within this month and the twelve before it, so it ends at the first day of next month at the latest.
        to: Optional[datetime.date] = None

        # One of the key's values, such as a team's name, or `(untagged)` for the cost without one. Never empty.
        value: Optional[str] = None

    
    @dataclass
    class DailyRequestBuilderGetRequestConfiguration(RequestConfiguration[DailyRequestBuilderGetQueryParameters]):
        """
        Configuration for the request such as headers, query parameters, and middleware options.
        """
        warn("This class is deprecated. Please use the generic RequestConfiguration class generated by the generator.", DeprecationWarning)
    

