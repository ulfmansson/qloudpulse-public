from __future__ import annotations
import datetime
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .measure import Measure
    from .rows_rows import Rows_rows

@dataclass
class Rows(AdditionalDataHolder, Parsable):
    """
    A report's rows for a window, oldest first, then by their dimensions in the order asked, so the same question gets the same answer.
    """
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # The columns the rows are grouped by, as asked.
    dimensions: Optional[list[str]] = None
    # The window's start, as asked.
    from_: Optional[datetime.datetime] = None
    # How long each row's bucket is. More values may be added in /v1: treat one you do not know as the grain you asked for.
    grain: Optional[str] = None
    # What each row holds, in the report's order.
    measures: Optional[list[Measure]] = None
    # The report's id.
    report: Optional[str] = None
    # The rows. A row with no value for a measure leaves it out.
    rows: Optional[list[Rows_rows]] = None
    # The window's end, as asked.
    to: Optional[datetime.datetime] = None
    # True when the window held more rows than `limit`: this is not all of it.
    truncated: Optional[bool] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> Rows:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: Rows
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return Rows()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .measure import Measure
        from .rows_rows import Rows_rows

        from .measure import Measure
        from .rows_rows import Rows_rows

        fields: dict[str, Callable[[Any], None]] = {
            "dimensions": lambda n : setattr(self, 'dimensions', n.get_collection_of_primitive_values(str)),
            "from": lambda n : setattr(self, 'from_', n.get_datetime_value()),
            "grain": lambda n : setattr(self, 'grain', n.get_str_value()),
            "measures": lambda n : setattr(self, 'measures', n.get_collection_of_object_values(Measure)),
            "report": lambda n : setattr(self, 'report', n.get_str_value()),
            "rows": lambda n : setattr(self, 'rows', n.get_collection_of_object_values(Rows_rows)),
            "to": lambda n : setattr(self, 'to', n.get_datetime_value()),
            "truncated": lambda n : setattr(self, 'truncated', n.get_bool_value()),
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
        writer.write_collection_of_primitive_values("dimensions", self.dimensions)
        writer.write_datetime_value("from", self.from_)
        writer.write_str_value("grain", self.grain)
        writer.write_collection_of_object_values("measures", self.measures)
        writer.write_str_value("report", self.report)
        writer.write_collection_of_object_values("rows", self.rows)
        writer.write_datetime_value("to", self.to)
        writer.write_bool_value("truncated", self.truncated)
        writer.write_additional_data_value(self.additional_data)
    

