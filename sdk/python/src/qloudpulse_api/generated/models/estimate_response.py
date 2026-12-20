from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .estimate_resource_estimate import EstimateResourceEstimate

@dataclass
class EstimateResponse(Parsable):
    # Names this estimate, so the change event sent after apply can refer to it. Only in an answer that was kept.
    estimate_id: Optional[str] = None
    # One answer per resource sent, those left the same included (an endpoint from before 2026-11-19 left them out).
    resources: Optional[list[EstimateResourceEstimate]] = None
    # Whether the endpoint kept the estimate (docs/adr/0140). false when the request said store: false or the company keeps nothing for every run: the answer then has no estimateId and no url, and nothing of the request was written. Left out by an endpoint from before 2026-11-21, which kept every estimate.
    stored: Optional[bool] = None
    # The estimate's page in the reports (docs/adr/0133). Only in an answer that was kept. The page names the resources from what was kept; a client from before 2026-11-21, which sent no names, added #names=<base64url of a JSON object of key to name>, which the page still reads.
    url: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> EstimateResponse:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: EstimateResponse
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return EstimateResponse()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .estimate_resource_estimate import EstimateResourceEstimate

        from .estimate_resource_estimate import EstimateResourceEstimate

        fields: dict[str, Callable[[Any], None]] = {
            "estimateId": lambda n : setattr(self, 'estimate_id', n.get_str_value()),
            "resources": lambda n : setattr(self, 'resources', n.get_collection_of_object_values(EstimateResourceEstimate)),
            "stored": lambda n : setattr(self, 'stored', n.get_bool_value()),
            "url": lambda n : setattr(self, 'url', n.get_str_value()),
        }
        return fields
    
    def serialize(self,writer: SerializationWriter) -> None:
        """
        Serializes information the current object
        param writer: Serialization writer to use to serialize this model
        Returns: None
        """
        if writer is None:
            raise TypeError("writer cannot be null.")
        writer.write_str_value("estimateId", self.estimate_id)
        writer.write_collection_of_object_values("resources", self.resources)
        writer.write_bool_value("stored", self.stored)
        writer.write_str_value("url", self.url)
    

