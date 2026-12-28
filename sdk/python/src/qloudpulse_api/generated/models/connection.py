from __future__ import annotations
import datetime
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .connection_status import Connection_status

@dataclass
class Connection(AdditionalDataHolder, Parsable):
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # When its credential last passed a check, where there is one.
    checked_at: Optional[datetime.datetime] = None
    # The start of the newest hour of its data (AWS), or when its agent last sent (a cluster). Null when none yet, or not known for its kind.
    latest: Optional[datetime.datetime] = None
    # The name your company gave it.
    name: Optional[str] = None
    # Why it is failing, in a word: `refused` (the role refuses us), `paused`, `stopped` (its data stopped), `silent` (a cluster that never sent), or the connection check's own word. Null unless failing.
    problem: Optional[str] = None
    # The provider's key: `aws`, `kubernetes`, `azure`, `google`, `digitalocean`, `datadog`, `anthropic` and the rest, as the connection's own page names it.
    provider: Optional[str] = None
    # What the connection's own page knows it by: an AWS account id, a cluster's name, a connection's id. Its address is `/v1/connections/{provider}/{ref}`.
    ref: Optional[str] = None
    # When it was connected, where that is kept.
    since: Optional[datetime.datetime] = None
    # `receiving`: its data is arriving. `waiting`: connected, its first data not in yet. `failing`: see `problem`. `checked`: a connection read with a key, whose key passed its latest check; nothing records when its data last arrived. `unknown`: what would tell could not be read just now. A word a later version adds reads as `unknown`.
    status: Optional[Connection_status] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> Connection:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: Connection
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return Connection()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .connection_status import Connection_status

        from .connection_status import Connection_status

        fields: dict[str, Callable[[Any], None]] = {
            "checkedAt": lambda n : setattr(self, 'checked_at', n.get_datetime_value()),
            "latest": lambda n : setattr(self, 'latest', n.get_datetime_value()),
            "name": lambda n : setattr(self, 'name', n.get_str_value()),
            "problem": lambda n : setattr(self, 'problem', n.get_str_value()),
            "provider": lambda n : setattr(self, 'provider', n.get_str_value()),
            "ref": lambda n : setattr(self, 'ref', n.get_str_value()),
            "since": lambda n : setattr(self, 'since', n.get_datetime_value()),
            "status": lambda n : setattr(self, 'status', n.get_enum_value(Connection_status)),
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
        writer.write_datetime_value("checkedAt", self.checked_at)
        writer.write_datetime_value("latest", self.latest)
        writer.write_str_value("name", self.name)
        writer.write_str_value("problem", self.problem)
        writer.write_str_value("provider", self.provider)
        writer.write_str_value("ref", self.ref)
        writer.write_datetime_value("since", self.since)
        writer.write_enum_value("status", self.status)
        writer.write_additional_data_value(self.additional_data)
    

