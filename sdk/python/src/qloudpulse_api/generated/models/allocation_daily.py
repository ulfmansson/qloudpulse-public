from __future__ import annotations
import datetime
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .allocation_daily_days import AllocationDaily_days

@dataclass
class AllocationDaily(AdditionalDataHolder, Parsable):
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # What every amount is in, as ISO 4217.
    currency: Optional[str] = None
    # Each day the report holds in the window, oldest first.
    days: Optional[list[AllocationDaily_days]] = None
    # The first day, as asked.
    from_: Optional[datetime.date] = None
    # The tag key read: the one asked for, or the default.
    key: Optional[str] = None
    # The day after the last, as asked.
    to: Optional[datetime.date] = None
    # The value read, as asked; `(untagged)` for the cost without one.
    value: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> AllocationDaily:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: AllocationDaily
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return AllocationDaily()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .allocation_daily_days import AllocationDaily_days

        from .allocation_daily_days import AllocationDaily_days

        fields: dict[str, Callable[[Any], None]] = {
            "currency": lambda n : setattr(self, 'currency', n.get_str_value()),
            "days": lambda n : setattr(self, 'days', n.get_collection_of_object_values(AllocationDaily_days)),
            "from": lambda n : setattr(self, 'from_', n.get_date_value()),
            "key": lambda n : setattr(self, 'key', n.get_str_value()),
            "to": lambda n : setattr(self, 'to', n.get_date_value()),
            "value": lambda n : setattr(self, 'value', n.get_str_value()),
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
        writer.write_str_value("currency", self.currency)
        writer.write_collection_of_object_values("days", self.days)
        writer.write_date_value("from", self.from_)
        writer.write_str_value("key", self.key)
        writer.write_date_value("to", self.to)
        writer.write_str_value("value", self.value)
        writer.write_additional_data_value(self.additional_data)
    

