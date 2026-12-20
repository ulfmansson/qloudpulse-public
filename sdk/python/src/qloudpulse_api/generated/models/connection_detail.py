from __future__ import annotations
import datetime
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .connection_detail_collect import ConnectionDetail_collect
    from .connection_detail_status import ConnectionDetail_status
    from .connection_step import ConnectionStep

@dataclass
class ConnectionDetail(AdditionalDataHolder, Parsable):
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # When this was worked out.
    at: Optional[datetime.datetime] = None
    # The setup of the `qloudpulse-collect` source that feeds the account, where one does.
    collect: Optional[ConnectionDetail_collect] = None
    # Whether a client can stop polling: it is `receiving`, it is `checked`, or its collect source's figures are ready.
    done: Optional[bool] = None
    # As in `/v1/connections`: the start of the newest hour of its data (AWS), or when it last sent (a cluster); null before its first figure.
    latest: Optional[datetime.datetime] = None
    # The name your company gave it, or the account where it has none.
    name: Optional[str] = None
    # As in `/v1/connections`.
    problem: Optional[str] = None
    # As asked.
    provider: Optional[str] = None
    # As asked.
    ref: Optional[str] = None
    # `receiving`: its data is arriving. `waiting`: connected, its first data not in yet. `failing`: see `problem`. `checked`: a connection read with a key, whose key passed its latest check; nothing records when its data last arrived. `unknown`: what would tell could not be read just now. A word a later version adds reads as `unknown`.
    status: Optional[ConnectionDetail_status] = None
    # The connection's own steps, in order. Empty for an account only a collect source feeds.
    steps: Optional[list[ConnectionStep]] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> ConnectionDetail:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: ConnectionDetail
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return ConnectionDetail()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .connection_detail_collect import ConnectionDetail_collect
        from .connection_detail_status import ConnectionDetail_status
        from .connection_step import ConnectionStep

        from .connection_detail_collect import ConnectionDetail_collect
        from .connection_detail_status import ConnectionDetail_status
        from .connection_step import ConnectionStep

        fields: dict[str, Callable[[Any], None]] = {
            "at": lambda n : setattr(self, 'at', n.get_datetime_value()),
            "collect": lambda n : setattr(self, 'collect', n.get_object_value(ConnectionDetail_collect)),
            "done": lambda n : setattr(self, 'done', n.get_bool_value()),
            "latest": lambda n : setattr(self, 'latest', n.get_datetime_value()),
            "name": lambda n : setattr(self, 'name', n.get_str_value()),
            "problem": lambda n : setattr(self, 'problem', n.get_str_value()),
            "provider": lambda n : setattr(self, 'provider', n.get_str_value()),
            "ref": lambda n : setattr(self, 'ref', n.get_str_value()),
            "status": lambda n : setattr(self, 'status', n.get_enum_value(ConnectionDetail_status)),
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
        writer.write_datetime_value("at", self.at)
        writer.write_object_value("collect", self.collect)
        writer.write_bool_value("done", self.done)
        writer.write_datetime_value("latest", self.latest)
        writer.write_str_value("name", self.name)
        writer.write_str_value("problem", self.problem)
        writer.write_str_value("provider", self.provider)
        writer.write_str_value("ref", self.ref)
        writer.write_enum_value("status", self.status)
        writer.write_collection_of_object_values("steps", self.steps)
        writer.write_additional_data_value(self.additional_data)
    

