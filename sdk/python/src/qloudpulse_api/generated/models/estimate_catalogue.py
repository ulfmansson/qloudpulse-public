from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .estimate_catalogue_client import EstimateCatalogue_client
    from .estimate_catalogue_free import EstimateCatalogue_free
    from .estimate_catalogue_types import EstimateCatalogue_types

@dataclass
class EstimateCatalogue(Parsable):
    """
    The answer to a catalogueQuestion: of the types asked, those the endpoint prices and the attributes the client sends for each, the providers whose other types are counted as not priced, and the client versions. Also what --catalogue reads from a file.
    """
    # The qloudpulse-stack releases this install expects. An older client than latest says a newer one is out; the endpoint refuses one below minimum.
    client: Optional[EstimateCatalogue_client] = None
    # The description property
    description: Optional[str] = None
    # Of the types asked, those AWS charges nothing for of their own, with why, from AWS's pricing pages. The client counts them as no cost: not sent, and not under notPriced.
    free: Optional[list[EstimateCatalogue_free]] = None
    # Pulumi packages, such as aws, whose types outside the list are counted under notPriced. For a plan, the provider's type, the last part of its address: aws for registry.terraform.io/hashicorp/aws.
    providers: Optional[list[str]] = None
    # The types property
    types: Optional[list[EstimateCatalogue_types]] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> EstimateCatalogue:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: EstimateCatalogue
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return EstimateCatalogue()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .estimate_catalogue_client import EstimateCatalogue_client
        from .estimate_catalogue_free import EstimateCatalogue_free
        from .estimate_catalogue_types import EstimateCatalogue_types

        from .estimate_catalogue_client import EstimateCatalogue_client
        from .estimate_catalogue_free import EstimateCatalogue_free
        from .estimate_catalogue_types import EstimateCatalogue_types

        fields: dict[str, Callable[[Any], None]] = {
            "client": lambda n : setattr(self, 'client', n.get_object_value(EstimateCatalogue_client)),
            "description": lambda n : setattr(self, 'description', n.get_str_value()),
            "free": lambda n : setattr(self, 'free', n.get_collection_of_object_values(EstimateCatalogue_free)),
            "providers": lambda n : setattr(self, 'providers', n.get_collection_of_primitive_values(str)),
            "types": lambda n : setattr(self, 'types', n.get_collection_of_object_values(EstimateCatalogue_types)),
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
        writer.write_object_value("client", self.client)
        writer.write_str_value("description", self.description)
        writer.write_collection_of_object_values("free", self.free)
        writer.write_collection_of_primitive_values("providers", self.providers)
        writer.write_collection_of_object_values("types", self.types)
    

