from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .measure import Measure
    from .report_dimensions import Report_dimensions

@dataclass
class Report(AdditionalDataHolder, Parsable):
    """
    A report your company can read: what its rows can be grouped by, and what they hold.
    """
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # What its rows can be grouped by (`groupBy`) and filtered on (`filter`, `exclude`). Columns follow the report's definition and may change with it.
    dimensions: Optional[list[Report_dimensions]] = None
    # The heading the app lists it under.
    group: Optional[str] = None
    # Its id, for `GET /v1/reports/{report}`. Ids follow the app's reports, which are published as qloudpulse adds and improves them: one may be renamed or removed, so read the list rather than keep ids.
    id: Optional[str] = None
    # What its rows hold, each with its unit. Columns follow the report's definition and may change with it.
    measures: Optional[list[Measure]] = None
    # True while its figures may still change, such as before the bill holds the day.
    provisional: Optional[bool] = None
    # What it shows, in a sentence.
    summary: Optional[str] = None
    # Its name in the app.
    title: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> Report:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: Report
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return Report()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .measure import Measure
        from .report_dimensions import Report_dimensions

        from .measure import Measure
        from .report_dimensions import Report_dimensions

        fields: dict[str, Callable[[Any], None]] = {
            "dimensions": lambda n : setattr(self, 'dimensions', n.get_collection_of_object_values(Report_dimensions)),
            "group": lambda n : setattr(self, 'group', n.get_str_value()),
            "id": lambda n : setattr(self, 'id', n.get_str_value()),
            "measures": lambda n : setattr(self, 'measures', n.get_collection_of_object_values(Measure)),
            "provisional": lambda n : setattr(self, 'provisional', n.get_bool_value()),
            "summary": lambda n : setattr(self, 'summary', n.get_str_value()),
            "title": lambda n : setattr(self, 'title', n.get_str_value()),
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
        writer.write_collection_of_object_values("dimensions", self.dimensions)
        writer.write_str_value("group", self.group)
        writer.write_str_value("id", self.id)
        writer.write_collection_of_object_values("measures", self.measures)
        writer.write_bool_value("provisional", self.provisional)
        writer.write_str_value("summary", self.summary)
        writer.write_str_value("title", self.title)
        writer.write_additional_data_value(self.additional_data)
    

