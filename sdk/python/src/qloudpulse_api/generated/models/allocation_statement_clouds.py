from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

@dataclass
class AllocationStatement_clouds(AdditionalDataHolder, Parsable):
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # As its bill names it, as in `GET /v1/costs`: `AWS`, `Microsoft`.
    provider: Optional[str] = None
    # Where its own bill of the month stands. More values may be added in /v1: treat one you do not know as `preliminary`.
    state: Optional[str] = None
    # Whether any of its cost carries a value of the key. False when its bill has no tags: then all of its cost is untagged.
    tagged: Optional[bool] = None
    # Its untagged cost no shared cost took. A decimal string, never rounded. Null for a partial key.
    untagged: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> AllocationStatement_clouds:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: AllocationStatement_clouds
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return AllocationStatement_clouds()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        fields: dict[str, Callable[[Any], None]] = {
            "provider": lambda n : setattr(self, 'provider', n.get_str_value()),
            "state": lambda n : setattr(self, 'state', n.get_str_value()),
            "tagged": lambda n : setattr(self, 'tagged', n.get_bool_value()),
            "untagged": lambda n : setattr(self, 'untagged', n.get_str_value()),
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
        writer.write_str_value("provider", self.provider)
        writer.write_str_value("state", self.state)
        writer.write_bool_value("tagged", self.tagged)
        writer.write_str_value("untagged", self.untagged)
        writer.write_additional_data_value(self.additional_data)
    

