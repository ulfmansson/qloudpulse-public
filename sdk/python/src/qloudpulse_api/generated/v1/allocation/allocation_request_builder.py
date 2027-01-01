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
    from ...models.allocation_statement import AllocationStatement
    from ...models.problem import Problem
    from .daily.daily_request_builder import DailyRequestBuilder

class AllocationRequestBuilder(BaseRequestBuilder):
    """
    Builds and executes requests for operations under /v1/allocation
    """
    def __init__(self,request_adapter: RequestAdapter, path_parameters: Union[str, dict[str, Any]]) -> None:
        """
        Instantiates a new AllocationRequestBuilder and sets the default values.
        param path_parameters: The raw url or the url-template parameters for the request.
        param request_adapter: The request adapter to use to execute the requests.
        Returns: None
        """
        super().__init__(request_adapter, "{+baseurl}/v1/allocation{?cloud*,key*,month*}", path_parameters)
    
    async def get(self,request_configuration: Optional[RequestConfiguration[AllocationRequestBuilderGetQueryParameters]] = None) -> Optional[AllocationStatement]:
        """
        The month's showback statement for one of your tag keys (docs/adr/0113): each value's direct cost, its share of each shared cost and its total, and what was left untagged. Without `cloud` the figures are AWS's alone. With `cloud=all` they are the same as the Allocation page's, to the cent. In work: cost from clouds other than AWS is not read here yet. Until it is, `cloud=all` gives AWS's figures alone. `state` says where the month's bill stands (docs/adr/0120): `open` for this month, `preliminary` until AWS has finalized every day of it, then `closed`. This month's figures run to its end on the run rate (`projected`), so they change until it ends. Amounts are decimal strings, never rounded, in `currency`. With `cloud` they are every cloud's or one cloud's: `clouds` then says whose cost it is, each with the state of its own bill, and `state` is `closed` once all of those bills are final. Azure bills and uploaded bills do not say yet that they are final. Each cloud's part of a shared cost is split on its own, so one cloud's cost never changes how another cloud's part is split. Days a cloud's bill does not hold yet are estimated at the average of its last 7 days. Other clouds' cost includes tax; AWS's does not.
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: Optional[AllocationStatement]
        """
        request_info = self.to_get_request_information(
            request_configuration
        )
        from ...models.problem import Problem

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
        from ...models.allocation_statement import AllocationStatement

        return await self.request_adapter.send_async(request_info, AllocationStatement, error_mapping)
    
    def to_get_request_information(self,request_configuration: Optional[RequestConfiguration[AllocationRequestBuilderGetQueryParameters]] = None) -> RequestInformation:
        """
        The month's showback statement for one of your tag keys (docs/adr/0113): each value's direct cost, its share of each shared cost and its total, and what was left untagged. Without `cloud` the figures are AWS's alone. With `cloud=all` they are the same as the Allocation page's, to the cent. In work: cost from clouds other than AWS is not read here yet. Until it is, `cloud=all` gives AWS's figures alone. `state` says where the month's bill stands (docs/adr/0120): `open` for this month, `preliminary` until AWS has finalized every day of it, then `closed`. This month's figures run to its end on the run rate (`projected`), so they change until it ends. Amounts are decimal strings, never rounded, in `currency`. With `cloud` they are every cloud's or one cloud's: `clouds` then says whose cost it is, each with the state of its own bill, and `state` is `closed` once all of those bills are final. Azure bills and uploaded bills do not say yet that they are final. Each cloud's part of a shared cost is split on its own, so one cloud's cost never changes how another cloud's part is split. Days a cloud's bill does not hold yet are estimated at the average of its last 7 days. Other clouds' cost includes tax; AWS's does not.
        param request_configuration: Configuration for the request such as headers, query parameters, and middleware options.
        Returns: RequestInformation
        """
        request_info = RequestInformation(Method.GET, self.url_template, self.path_parameters)
        request_info.configure(request_configuration)
        request_info.headers.try_add("Accept", "application/json")
        return request_info
    
    def with_url(self,raw_url: str) -> AllocationRequestBuilder:
        """
        Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
        param raw_url: The raw URL to use for the request builder.
        Returns: AllocationRequestBuilder
        """
        if raw_url is None:
            raise TypeError("raw_url cannot be null.")
        return AllocationRequestBuilder(self.request_adapter, raw_url)
    
    @property
    def daily(self) -> DailyRequestBuilder:
        """
        The daily property
        """
        from .daily.daily_request_builder import DailyRequestBuilder

        return DailyRequestBuilder(self.request_adapter, self.path_parameters)
    
    @dataclass
    class AllocationRequestBuilderGetQueryParameters():
        """
        The month's showback statement for one of your tag keys (docs/adr/0113): each value's direct cost, its share of each shared cost and its total, and what was left untagged. Without `cloud` the figures are AWS's alone. With `cloud=all` they are the same as the Allocation page's, to the cent. In work: cost from clouds other than AWS is not read here yet. Until it is, `cloud=all` gives AWS's figures alone. `state` says where the month's bill stands (docs/adr/0120): `open` for this month, `preliminary` until AWS has finalized every day of it, then `closed`. This month's figures run to its end on the run rate (`projected`), so they change until it ends. Amounts are decimal strings, never rounded, in `currency`. With `cloud` they are every cloud's or one cloud's: `clouds` then says whose cost it is, each with the state of its own bill, and `state` is `closed` once all of those bills are final. Azure bills and uploaded bills do not say yet that they are final. Each cloud's part of a shared cost is split on its own, so one cloud's cost never changes how another cloud's part is split. Days a cloud's bill does not hold yet are estimated at the average of its last 7 days. Other clouds' cost includes tax; AWS's does not.
        """
        # `all` for every cloud's cost, or one cloud's key, such as `azure`. Without it, AWS's alone, as before this parameter was added. A cloud from an uploaded bill that `/v1/connections` has no key for is counted in `all` only. In work: cost from clouds other than AWS is not read here yet. Until it is, `all` gives AWS's figures alone, and another cloud's key gives no cost.
        cloud: Optional[str] = None

        # A tag key from `keys`. Without it, `Team` when your bill has it, else the first key.
        key: Optional[str] = None

        # This month or one of the twelve before it, as `2026-11`. Without it, this month.
        month: Optional[str] = None

    
    @dataclass
    class AllocationRequestBuilderGetRequestConfiguration(RequestConfiguration[AllocationRequestBuilderGetQueryParameters]):
        """
        Configuration for the request such as headers, query parameters, and middleware options.
        """
        warn("This class is deprecated. Please use the generic RequestConfiguration class generated by the generator.", DeprecationWarning)
    

