from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.api_error import APIError
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .ingested400_error_problems import Ingested400Error_problems

@dataclass
class Ingested400Error(APIError, AdditionalDataHolder, Parsable):
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # This case: what was refused and what to change.
    detail: Optional[str] = None
    # The path that was asked for.
    instance: Optional[str] = None
    # On a 400, one entry per refused event.
    problems: Optional[list[Ingested400Error_problems]] = None
    # On `POST /v1/estimates`, each reason the request was refused, on its own.
    reasons: Optional[list[str]] = None
    # The HTTP status code.
    status: Optional[int] = None
    # How many events were taken: 0 on a 400.
    taken: Optional[int] = None
    # What went wrong, short and the same for every case of it.
    title: Optional[str] = None
    # What kind of refusal it is: a URI from `components.x-problems`, each an anchor on the API reference that says what it means. Tell refusals apart by it, not by `title`. A type keeps its meaning; new ones may be added, so handle one you do not know by its `status`.
    type: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> Ingested400Error:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: Ingested400Error
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return Ingested400Error()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .ingested400_error_problems import Ingested400Error_problems

        from .ingested400_error_problems import Ingested400Error_problems

        fields: dict[str, Callable[[Any], None]] = {
            "detail": lambda n : setattr(self, 'detail', n.get_str_value()),
            "instance": lambda n : setattr(self, 'instance', n.get_str_value()),
            "problems": lambda n : setattr(self, 'problems', n.get_collection_of_object_values(Ingested400Error_problems)),
            "reasons": lambda n : setattr(self, 'reasons', n.get_collection_of_primitive_values(str)),
            "status": lambda n : setattr(self, 'status', n.get_int_value()),
            "taken": lambda n : setattr(self, 'taken', n.get_int_value()),
            "title": lambda n : setattr(self, 'title', n.get_str_value()),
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
        writer.write_str_value("detail", self.detail)
        writer.write_str_value("instance", self.instance)
        writer.write_collection_of_object_values("problems", self.problems)
        writer.write_collection_of_primitive_values("reasons", self.reasons)
        writer.write_int_value("status", self.status)
        writer.write_int_value("taken", self.taken)
        writer.write_str_value("title", self.title)
        writer.write_str_value("type", self.type)
        writer.write_additional_data_value(self.additional_data)
    
    @property
    def primary_message(self) -> Optional[str]:
        """
        The primary error message.
        """
        return super().message

