from __future__ import annotations
from collections.abc import Callable
from kiota_abstractions.base_request_builder import BaseRequestBuilder
from kiota_abstractions.get_path_parameters import get_path_parameters
from kiota_abstractions.request_adapter import RequestAdapter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .item.with_ref_item_request_builder import WithRefItemRequestBuilder

class WithProviderItemRequestBuilder(BaseRequestBuilder):
    """
    Builds and executes requests for operations under /v1/connections/{provider}
    """
    def __init__(self,request_adapter: RequestAdapter, path_parameters: Union[str, dict[str, Any]]) -> None:
        """
        Instantiates a new WithProviderItemRequestBuilder and sets the default values.
        param path_parameters: The raw url or the url-template parameters for the request.
        param request_adapter: The request adapter to use to execute the requests.
        Returns: None
        """
        super().__init__(request_adapter, "{+baseurl}/v1/connections/{provider}", path_parameters)
    
    def by_ref(self,ref: str) -> WithRefItemRequestBuilder:
        """
        Gets an item from the qloudpulse_api.generated.v1.connections.item.item collection
        param ref: The connection's `ref`, as `/v1/connections` gives it: an AWS account id, a cluster's name, a connection's id.
        Returns: WithRefItemRequestBuilder
        """
        if ref is None:
            raise TypeError("ref cannot be null.")
        from .item.with_ref_item_request_builder import WithRefItemRequestBuilder

        url_tpl_params = get_path_parameters(self.path_parameters)
        url_tpl_params["ref"] = ref
        return WithRefItemRequestBuilder(self.request_adapter, url_tpl_params)
    

