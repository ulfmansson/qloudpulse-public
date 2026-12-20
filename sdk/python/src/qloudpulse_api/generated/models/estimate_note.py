from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .estimate_note_kind import EstimateNote_kind
    from .estimate_note_risk import EstimateNote_risk

@dataclass
class EstimateNote(Parsable):
    # saving: a cheaper choice from the savings catalogue. usage: what an existing resource used. info: anything else.
    kind: Optional[EstimateNote_kind] = None
    # The monthlySaving property
    monthly_saving: Optional[float] = None
    # The recommendation type's risk (docs/adr/0116).
    risk: Optional[EstimateNote_risk] = None
    # The text property
    text: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> EstimateNote:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: EstimateNote
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return EstimateNote()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .estimate_note_kind import EstimateNote_kind
        from .estimate_note_risk import EstimateNote_risk

        from .estimate_note_kind import EstimateNote_kind
        from .estimate_note_risk import EstimateNote_risk

        fields: dict[str, Callable[[Any], None]] = {
            "kind": lambda n : setattr(self, 'kind', n.get_enum_value(EstimateNote_kind)),
            "monthlySaving": lambda n : setattr(self, 'monthly_saving', n.get_float_value()),
            "risk": lambda n : setattr(self, 'risk', n.get_enum_value(EstimateNote_risk)),
            "text": lambda n : setattr(self, 'text', n.get_str_value()),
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
        writer.write_enum_value("kind", self.kind)
        writer.write_float_value("monthlySaving", self.monthly_saving)
        writer.write_enum_value("risk", self.risk)
        writer.write_str_value("text", self.text)
    

