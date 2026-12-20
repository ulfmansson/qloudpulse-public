from __future__ import annotations
import datetime
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

@dataclass
class AllocationDaily_days(AdditionalDataHolder, Parsable):
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # Whether the day's figures can still change: `final` once AWS has finalized the bill, `estimated` before, `run-rate` for days the bill does not hold yet. Null where the report does not say. More values may be added in /v1.
    bill_status: Optional[str] = None
    # The day property
    day: Optional[datetime.date] = None
    # The value's own cost that day that no shared cost took. A decimal string, never rounded.
    direct: Optional[str] = None
    # Its share of the key's shared costs that day. A decimal string, never rounded.
    shared: Optional[str] = None
    # A decimal string, never rounded.
    total: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> AllocationDaily_days:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: AllocationDaily_days
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return AllocationDaily_days()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        fields: dict[str, Callable[[Any], None]] = {
            "billStatus": lambda n : setattr(self, 'bill_status', n.get_str_value()),
            "day": lambda n : setattr(self, 'day', n.get_date_value()),
            "direct": lambda n : setattr(self, 'direct', n.get_str_value()),
            "shared": lambda n : setattr(self, 'shared', n.get_str_value()),
            "total": lambda n : setattr(self, 'total', n.get_str_value()),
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
        writer.write_str_value("billStatus", self.bill_status)
        writer.write_date_value("day", self.day)
        writer.write_str_value("direct", self.direct)
        writer.write_str_value("shared", self.shared)
        writer.write_str_value("total", self.total)
        writer.write_additional_data_value(self.additional_data)
    

