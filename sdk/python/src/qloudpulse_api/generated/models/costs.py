from __future__ import annotations
import datetime
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .costs_complete import Costs_complete
    from .costs_grain import Costs_grain
    from .costs_group_by import Costs_groupBy
    from .cost_row import CostRow

@dataclass
class Costs(AdditionalDataHolder, Parsable):
    """
    The bill for a window, grouped by FOCUS columns.
    """
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # For each provider with rows in the window, the last day its bill holds within the filters and the key's accounts, whatever the window's end. A day after it has no figures yet.
    complete: Optional[list[Costs_complete]] = None
    # The from property
    from_: Optional[datetime.date] = None
    # The grain property
    grain: Optional[Costs_grain] = None
    # The columns grouped by, once each, without `BillingCurrency`, which every row has.
    group_by: Optional[list[Costs_groupBy]] = None
    # The rows property
    rows: Optional[list[CostRow]] = None
    # The day after the last.
    to: Optional[datetime.date] = None
    # More rows matched than `limit`: ask for a shorter window, fewer groups or a higher limit.
    truncated: Optional[bool] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> Costs:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: Costs
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return Costs()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .costs_complete import Costs_complete
        from .costs_grain import Costs_grain
        from .costs_group_by import Costs_groupBy
        from .cost_row import CostRow

        from .costs_complete import Costs_complete
        from .costs_grain import Costs_grain
        from .costs_group_by import Costs_groupBy
        from .cost_row import CostRow

        fields: dict[str, Callable[[Any], None]] = {
            "complete": lambda n : setattr(self, 'complete', n.get_collection_of_object_values(Costs_complete)),
            "from": lambda n : setattr(self, 'from_', n.get_date_value()),
            "grain": lambda n : setattr(self, 'grain', n.get_enum_value(Costs_grain)),
            "groupBy": lambda n : setattr(self, 'group_by', n.get_collection_of_enum_values(Costs_groupBy)),
            "rows": lambda n : setattr(self, 'rows', n.get_collection_of_object_values(CostRow)),
            "to": lambda n : setattr(self, 'to', n.get_date_value()),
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
        writer.write_collection_of_object_values("complete", self.complete)
        writer.write_date_value("from", self.from_)
        writer.write_enum_value("grain", self.grain)
        writer.write_collection_of_enum_values("groupBy", self.group_by)
        writer.write_collection_of_object_values("rows", self.rows)
        writer.write_date_value("to", self.to)
        writer.write_bool_value("truncated", self.truncated)
        writer.write_additional_data_value(self.additional_data)
    

