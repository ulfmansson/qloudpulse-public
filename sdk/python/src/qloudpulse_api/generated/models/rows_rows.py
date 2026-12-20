from __future__ import annotations
import datetime
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .rows_rows_dimensions import Rows_rows_dimensions
    from .rows_rows_measures import Rows_rows_measures

@dataclass
class Rows_rows(AdditionalDataHolder, Parsable):
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # The start of the row's hour, day, week or month.
    bucket: Optional[datetime.datetime] = None
    # The row's value of each column grouped by.
    dimensions: Optional[Rows_rows_dimensions] = None
    # Each measure as a decimal string; one with no value is left out.
    measures: Optional[Rows_rows_measures] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> Rows_rows:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: Rows_rows
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return Rows_rows()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .rows_rows_dimensions import Rows_rows_dimensions
        from .rows_rows_measures import Rows_rows_measures

        from .rows_rows_dimensions import Rows_rows_dimensions
        from .rows_rows_measures import Rows_rows_measures

        fields: dict[str, Callable[[Any], None]] = {
            "bucket": lambda n : setattr(self, 'bucket', n.get_datetime_value()),
            "dimensions": lambda n : setattr(self, 'dimensions', n.get_object_value(Rows_rows_dimensions)),
            "measures": lambda n : setattr(self, 'measures', n.get_object_value(Rows_rows_measures)),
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
        writer.write_datetime_value("bucket", self.bucket)
        writer.write_object_value("dimensions", self.dimensions)
        writer.write_object_value("measures", self.measures)
        writer.write_additional_data_value(self.additional_data)
    

