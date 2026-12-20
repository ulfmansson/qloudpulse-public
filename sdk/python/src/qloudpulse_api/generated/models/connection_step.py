from __future__ import annotations
import datetime
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

@dataclass
class ConnectionStep(AdditionalDataHolder, Parsable):
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # When it happened. Null while it has not, or where nothing records when.
    at: Optional[datetime.datetime] = None
    # The done property
    done: Optional[bool] = None
    # For the connection: `connected`, `credential_checked` (not for a cluster) and `first_figure` (AWS and clusters). For a collect source: `connected`, `role_works`, `bundle_sent`, `bundle_received`, `bundle_read`, `figures_ready`.
    name: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> ConnectionStep:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: ConnectionStep
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return ConnectionStep()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        fields: dict[str, Callable[[Any], None]] = {
            "at": lambda n : setattr(self, 'at', n.get_datetime_value()),
            "done": lambda n : setattr(self, 'done', n.get_bool_value()),
            "name": lambda n : setattr(self, 'name', n.get_str_value()),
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
        writer.write_datetime_value("at", self.at)
        writer.write_bool_value("done", self.done)
        writer.write_str_value("name", self.name)
        writer.write_additional_data_value(self.additional_data)
    

