from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .exports_post_request_body_kind import ExportsPostRequestBody_kind

@dataclass
class ExportsPostRequestBody(AdditionalDataHolder, Parsable):
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # The first month, such as 2026-01.
    from_: Optional[str] = None
    # `focus`: the bill as FOCUS 1.0. `everything`: all of it, as a zip.
    kind: Optional[ExportsPostRequestBody_kind] = None
    # The last month, whole: this month at the latest, at most 12 after from.
    to: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> ExportsPostRequestBody:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: ExportsPostRequestBody
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return ExportsPostRequestBody()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .exports_post_request_body_kind import ExportsPostRequestBody_kind

        from .exports_post_request_body_kind import ExportsPostRequestBody_kind

        fields: dict[str, Callable[[Any], None]] = {
            "from": lambda n : setattr(self, 'from_', n.get_str_value()),
            "kind": lambda n : setattr(self, 'kind', n.get_enum_value(ExportsPostRequestBody_kind)),
            "to": lambda n : setattr(self, 'to', n.get_str_value()),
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
        writer.write_str_value("from", self.from_)
        writer.write_enum_value("kind", self.kind)
        writer.write_str_value("to", self.to)
        writer.write_additional_data_value(self.additional_data)
    

