from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .ingested_problems import Ingested_problems

@dataclass
class Ingested(AdditionalDataHolder, Parsable):
    """
    What `POST /v1/events` answers: how many events were taken, and for a 400 each refused event's place in `events` (0 for a single event) and why. A batch is taken whole or not at all.
    """
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # On a 400, one entry per refused event.
    problems: Optional[list[Ingested_problems]] = None
    # How many events were taken: 0 on a 400.
    taken: Optional[int] = None
    # `Taken`, or `Refused: nothing was taken`.
    title: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> Ingested:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: Ingested
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return Ingested()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .ingested_problems import Ingested_problems

        from .ingested_problems import Ingested_problems

        fields: dict[str, Callable[[Any], None]] = {
            "problems": lambda n : setattr(self, 'problems', n.get_collection_of_object_values(Ingested_problems)),
            "taken": lambda n : setattr(self, 'taken', n.get_int_value()),
            "title": lambda n : setattr(self, 'title', n.get_str_value()),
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
        writer.write_collection_of_object_values("problems", self.problems)
        writer.write_int_value("taken", self.taken)
        writer.write_str_value("title", self.title)
        writer.write_additional_data_value(self.additional_data)
    

