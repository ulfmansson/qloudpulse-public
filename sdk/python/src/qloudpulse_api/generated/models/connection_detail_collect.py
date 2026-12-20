from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .connection_step import ConnectionStep

@dataclass
class ConnectionDetail_collect(AdditionalDataHolder, Parsable):
    """
    The setup of the `qloudpulse-collect` source that feeds the account, where one does.
    """
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # Its figures are ready.
    done: Optional[bool] = None
    # Whether its client reported any step. False where it reports none, so its first three steps stay blank whatever happened.
    reported: Optional[bool] = None
    # The source's `source_id`.
    source_id: Optional[str] = None
    # The steps property
    steps: Optional[list[ConnectionStep]] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> ConnectionDetail_collect:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: ConnectionDetail_collect
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return ConnectionDetail_collect()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .connection_step import ConnectionStep

        from .connection_step import ConnectionStep

        fields: dict[str, Callable[[Any], None]] = {
            "done": lambda n : setattr(self, 'done', n.get_bool_value()),
            "reported": lambda n : setattr(self, 'reported', n.get_bool_value()),
            "sourceId": lambda n : setattr(self, 'source_id', n.get_str_value()),
            "steps": lambda n : setattr(self, 'steps', n.get_collection_of_object_values(ConnectionStep)),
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
        writer.write_bool_value("done", self.done)
        writer.write_bool_value("reported", self.reported)
        writer.write_str_value("sourceId", self.source_id)
        writer.write_collection_of_object_values("steps", self.steps)
        writer.write_additional_data_value(self.additional_data)
    

