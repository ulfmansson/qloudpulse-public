from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

@dataclass
class EstimateCatalogue_types(Parsable):
    # The paths that set its price, up to four steps: a.b takes b from the object a, or from every object in the list a.
    attributes: Optional[list[str]] = None
    # What the comment calls it.
    label: Optional[str] = None
    # Attributes whose value is another resource, sent as that resource's key under references.
    references: Optional[list[str]] = None
    # The type property
    type: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> EstimateCatalogue_types:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: EstimateCatalogue_types
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return EstimateCatalogue_types()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        fields: dict[str, Callable[[Any], None]] = {
            "attributes": lambda n : setattr(self, 'attributes', n.get_collection_of_primitive_values(str)),
            "label": lambda n : setattr(self, 'label', n.get_str_value()),
            "references": lambda n : setattr(self, 'references', n.get_collection_of_primitive_values(str)),
            "type": lambda n : setattr(self, 'type', n.get_str_value()),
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
        writer.write_collection_of_primitive_values("attributes", self.attributes)
        writer.write_str_value("label", self.label)
        writer.write_collection_of_primitive_values("references", self.references)
        writer.write_str_value("type", self.type)
    

