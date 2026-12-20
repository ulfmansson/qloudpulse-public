from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

@dataclass
class EstimateCatalogue_client(Parsable):
    """
    The qloudpulse-stack releases this install expects. An older client than latest says a newer one is out; the endpoint refuses one below minimum.
    """
    # The download property
    download: Optional[str] = None
    # The latest property
    latest: Optional[str] = None
    # The minimum property
    minimum: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> EstimateCatalogue_client:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: EstimateCatalogue_client
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return EstimateCatalogue_client()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        fields: dict[str, Callable[[Any], None]] = {
            "download": lambda n : setattr(self, 'download', n.get_str_value()),
            "latest": lambda n : setattr(self, 'latest', n.get_str_value()),
            "minimum": lambda n : setattr(self, 'minimum', n.get_str_value()),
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
        writer.write_str_value("download", self.download)
        writer.write_str_value("latest", self.latest)
        writer.write_str_value("minimum", self.minimum)
    

