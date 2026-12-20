from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .estimate_catalogue_question_tool import EstimateCatalogueQuestion_tool

@dataclass
class EstimateCatalogueQuestion(Parsable):
    """
    POST /api/report/public/estimates/catalogue: the resource types the client found in a preview or a plan, type names only. Open without a token.
    """
    # What the types were read from; pulumi when left out. With terraform or opentofu the types are a plan's, such as aws_db_instance, and the answer is in a plan's names: each type, and its attributes and references in snake_case.
    tool: Optional[EstimateCatalogueQuestion_tool] = None
    # The types property
    types: Optional[list[str]] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> EstimateCatalogueQuestion:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: EstimateCatalogueQuestion
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return EstimateCatalogueQuestion()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .estimate_catalogue_question_tool import EstimateCatalogueQuestion_tool

        from .estimate_catalogue_question_tool import EstimateCatalogueQuestion_tool

        fields: dict[str, Callable[[Any], None]] = {
            "tool": lambda n : setattr(self, 'tool', n.get_enum_value(EstimateCatalogueQuestion_tool)),
            "types": lambda n : setattr(self, 'types', n.get_collection_of_primitive_values(str)),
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
        writer.write_enum_value("tool", self.tool)
        writer.write_collection_of_primitive_values("types", self.types)
    

