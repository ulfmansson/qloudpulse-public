from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .estimate_note import EstimateNote
    from .estimate_resource_estimate_basis import EstimateResourceEstimate_basis

@dataclass
class EstimateResourceEstimate(Parsable):
    # For a share of other resources' cost, such as an ECS service's share of the Auto Scaling groups it runs on: their keys, or inventory:<region>/<capacity provider> for a group another stack holds, found in the company's AWS inventory. Those resources' own figures hold the cost already, so a total leaves this one out. Sent only when the request's features include allocations.
    allocated_from: Optional[list[str]] = None
    # What the figures come from: the rate the company's bill shows it pays, AWS's list price, or nothing.
    basis: Optional[EstimateResourceEstimate_basis] = None
    # The key property
    key: Optional[str] = None
    # For an allocated figure, how the cost was divided.
    method: Optional[str] = None
    # The monthlyAfter property
    monthly_after: Optional[float] = None
    # The monthlyBefore property
    monthly_before: Optional[float] = None
    # The notes property
    notes: Optional[list[EstimateNote]] = None
    # For a resource that costs nothing of its own, such as a task definition, launch template or capacity provider: the keys of the priced resources whose figures hold its cost.
    priced_with: Optional[list[str]] = None
    # Why a resource is not priced, or what its figures leave out.
    reason: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> EstimateResourceEstimate:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: EstimateResourceEstimate
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return EstimateResourceEstimate()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .estimate_note import EstimateNote
        from .estimate_resource_estimate_basis import EstimateResourceEstimate_basis

        from .estimate_note import EstimateNote
        from .estimate_resource_estimate_basis import EstimateResourceEstimate_basis

        fields: dict[str, Callable[[Any], None]] = {
            "allocatedFrom": lambda n : setattr(self, 'allocated_from', n.get_collection_of_primitive_values(str)),
            "basis": lambda n : setattr(self, 'basis', n.get_enum_value(EstimateResourceEstimate_basis)),
            "key": lambda n : setattr(self, 'key', n.get_str_value()),
            "method": lambda n : setattr(self, 'method', n.get_str_value()),
            "monthlyAfter": lambda n : setattr(self, 'monthly_after', n.get_float_value()),
            "monthlyBefore": lambda n : setattr(self, 'monthly_before', n.get_float_value()),
            "notes": lambda n : setattr(self, 'notes', n.get_collection_of_object_values(EstimateNote)),
            "pricedWith": lambda n : setattr(self, 'priced_with', n.get_collection_of_primitive_values(str)),
            "reason": lambda n : setattr(self, 'reason', n.get_str_value()),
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
        writer.write_collection_of_primitive_values("allocatedFrom", self.allocated_from)
        writer.write_enum_value("basis", self.basis)
        writer.write_str_value("key", self.key)
        writer.write_str_value("method", self.method)
        writer.write_float_value("monthlyAfter", self.monthly_after)
        writer.write_float_value("monthlyBefore", self.monthly_before)
        writer.write_collection_of_object_values("notes", self.notes)
        writer.write_collection_of_primitive_values("pricedWith", self.priced_with)
        writer.write_str_value("reason", self.reason)
    

