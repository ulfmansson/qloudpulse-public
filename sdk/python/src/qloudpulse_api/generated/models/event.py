from __future__ import annotations
import datetime
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .event_iac import Event_iac
    from .event_tags import Event_tags
    from .event_type import Event_type

@dataclass
class Event(AdditionalDataHolder, Parsable):
    """
    One change, marked on the cost charts. Only `title` is required. Fields the endpoint does not read are dropped.
    """
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # When it happened, with its offset, from 30 days back to an hour ahead. Without it, when it arrived.
    at: Optional[datetime.datetime] = None
    # Where; matched to the source's environment tag.
    environment: Optional[str] = None
    # What an infrastructure-as-code change touched, up to 1,000 resources, so the change can be followed to the cost it caused (docs/adr/0124). `qloudpulse-stack` writes it; the Events page shows its fields.
    iac: Optional[Event_iac] = None
    # Your own key for the event: one sent again with the same id replaces it, so a retry adds nothing twice.
    id: Optional[str] = None
    # What changed; matched to the source's service tag.
    service: Optional[str] = None
    # Your own; a tag with a cost tag's name is matched too.
    tags: Optional[Event_tags] = None
    # What the marker says. Up to 200 characters.
    title: Optional[str] = None
    # What kind of change. Without it, the source's kind. This list is what the route takes; it may take more in /v1, so a client that reads events back must expect types it does not know.
    type: Optional[Event_type] = None
    # The marker links to it. https only.
    url: Optional[str] = None
    # The release, tag or commit.
    version: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> Event:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: Event
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return Event()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .event_iac import Event_iac
        from .event_tags import Event_tags
        from .event_type import Event_type

        from .event_iac import Event_iac
        from .event_tags import Event_tags
        from .event_type import Event_type

        fields: dict[str, Callable[[Any], None]] = {
            "at": lambda n : setattr(self, 'at', n.get_datetime_value()),
            "environment": lambda n : setattr(self, 'environment', n.get_str_value()),
            "iac": lambda n : setattr(self, 'iac', n.get_object_value(Event_iac)),
            "id": lambda n : setattr(self, 'id', n.get_str_value()),
            "service": lambda n : setattr(self, 'service', n.get_str_value()),
            "tags": lambda n : setattr(self, 'tags', n.get_object_value(Event_tags)),
            "title": lambda n : setattr(self, 'title', n.get_str_value()),
            "type": lambda n : setattr(self, 'type', n.get_enum_value(Event_type)),
            "url": lambda n : setattr(self, 'url', n.get_str_value()),
            "version": lambda n : setattr(self, 'version', n.get_str_value()),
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
        writer.write_str_value("environment", self.environment)
        writer.write_object_value("iac", self.iac)
        writer.write_str_value("id", self.id)
        writer.write_str_value("service", self.service)
        writer.write_object_value("tags", self.tags)
        writer.write_str_value("title", self.title)
        writer.write_enum_value("type", self.type)
        writer.write_str_value("url", self.url)
        writer.write_str_value("version", self.version)
        writer.write_additional_data_value(self.additional_data)
    

