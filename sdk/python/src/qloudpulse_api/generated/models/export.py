from __future__ import annotations
import datetime
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union
from uuid import UUID

@dataclass
class Export(AdditionalDataHolder, Parsable):
    """
    An export and where it stands: `queued`, then `building`, then `ready` or `failed`. Kept 7 days from when it was asked for.
    """
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # When it and its file are deleted, 7 days after it was asked for.
    expires_at: Optional[datetime.datetime] = None
    # Where to download it, with the same key, once it is ready; a path on this host.
    file: Optional[str] = None
    # The file's name, once it is ready.
    file_name: Optional[str] = None
    # When its build ended, ready or failed.
    finished_at: Optional[datetime.datetime] = None
    # The first month, such as 2026-01.
    from_: Optional[str] = None
    # Its id, for `GET /v1/exports/{id}`.
    id: Optional[UUID] = None
    # `focus`: the bill as FOCUS 1.0. `everything`: one zip of all of it. More values may be added in /v1: treat one you do not know as a kind of file you do not read.
    kind: Optional[str] = None
    # Why it failed.
    reason: Optional[str] = None
    # When it was asked for.
    requested_at: Optional[datetime.datetime] = None
    # The file's size in bytes, compressed, once it is ready.
    size_bytes: Optional[int] = None
    # When its build started.
    started_at: Optional[datetime.datetime] = None
    # Where it stands. Poll `GET /v1/exports/{id}` until it is `ready` or `failed`. More values may be added in /v1: treat one you do not know as not ready yet, and keep polling until `finishedAt` is set.
    state: Optional[str] = None
    # The last month, whole.
    to: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> Export:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: Export
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return Export()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        fields: dict[str, Callable[[Any], None]] = {
            "expiresAt": lambda n : setattr(self, 'expires_at', n.get_datetime_value()),
            "file": lambda n : setattr(self, 'file', n.get_str_value()),
            "fileName": lambda n : setattr(self, 'file_name', n.get_str_value()),
            "finishedAt": lambda n : setattr(self, 'finished_at', n.get_datetime_value()),
            "from": lambda n : setattr(self, 'from_', n.get_str_value()),
            "id": lambda n : setattr(self, 'id', n.get_uuid_value()),
            "kind": lambda n : setattr(self, 'kind', n.get_str_value()),
            "reason": lambda n : setattr(self, 'reason', n.get_str_value()),
            "requestedAt": lambda n : setattr(self, 'requested_at', n.get_datetime_value()),
            "sizeBytes": lambda n : setattr(self, 'size_bytes', n.get_int_value()),
            "startedAt": lambda n : setattr(self, 'started_at', n.get_datetime_value()),
            "state": lambda n : setattr(self, 'state', n.get_str_value()),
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
        writer.write_datetime_value("expiresAt", self.expires_at)
        writer.write_str_value("file", self.file)
        writer.write_str_value("fileName", self.file_name)
        writer.write_datetime_value("finishedAt", self.finished_at)
        writer.write_str_value("from", self.from_)
        writer.write_uuid_value("id", self.id)
        writer.write_str_value("kind", self.kind)
        writer.write_str_value("reason", self.reason)
        writer.write_datetime_value("requestedAt", self.requested_at)
        writer.write_int_value("sizeBytes", self.size_bytes)
        writer.write_datetime_value("startedAt", self.started_at)
        writer.write_str_value("state", self.state)
        writer.write_str_value("to", self.to)
        writer.write_additional_data_value(self.additional_data)
    

