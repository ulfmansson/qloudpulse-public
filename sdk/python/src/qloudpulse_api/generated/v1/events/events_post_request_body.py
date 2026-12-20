from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import ComposedTypeWrapper, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from ...models.event import Event
    from .events_post_request_body_member1 import EventsPostRequestBodyMember1

@dataclass
class EventsPostRequestBody(ComposedTypeWrapper, Parsable):
    """
    Composed type wrapper for classes Event, EventsPostRequestBodyMember1
    """
    # Composed type representation for type Event
    event: Optional[Event] = None
    # Composed type representation for type EventsPostRequestBodyMember1
    events_post_request_body_member1: Optional[EventsPostRequestBodyMember1] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> EventsPostRequestBody:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: EventsPostRequestBody
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        try:
            child_node = parse_node.get_child_node("")
            mapping_value = child_node.get_str_value() if child_node else None
        except AttributeError:
            mapping_value = None
        result = EventsPostRequestBody()
        if mapping_value and mapping_value.casefold() == "Event".casefold():
            from ...models.event import Event

            result.event = Event()
        return result
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from ...models.event import Event
        from .events_post_request_body_member1 import EventsPostRequestBodyMember1

        if self.event:
            return self.event.get_field_deserializers()
        if self.events_post_request_body_member1:
            return self.events_post_request_body_member1.get_field_deserializers()
        return {}
    
    def serialize(self,writer: SerializationWriter) -> None:
        """
        Serializes information the current object
        param writer: Serialization writer to use to serialize this model
        Returns: None
        """
        if writer is None:
            raise TypeError("writer cannot be null.")
        if self.event is not None:
            writer.write_object_value(None, self.event)
        elif self.events_post_request_body_member1 is not None:
            writer.write_object_value(None, self.events_post_request_body_member1)
    

