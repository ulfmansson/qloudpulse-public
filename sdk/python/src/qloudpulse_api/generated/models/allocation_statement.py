from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .allocation_statement_clouds import AllocationStatement_clouds
    from .allocation_statement_lines import AllocationStatement_lines
    from .allocation_statement_not_counted import AllocationStatement_notCounted
    from .allocation_statement_shared_costs import AllocationStatement_sharedCosts

@dataclass
class AllocationStatement(AdditionalDataHolder, Parsable):
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # Only with `cloud`. The clouds with cost in the month; for a partial key, those its values have cost of their own on. Their `untagged` adds up to the statement's.
    clouds: Optional[list[AllocationStatement_clouds]] = None
    # What every amount is in, as ISO 4217.
    currency: Optional[str] = None
    # The tag key read: the one asked for, or the default. Null when your bill holds no tag key yet.
    key: Optional[str] = None
    # The tag keys a statement can be read for.
    keys: Optional[list[str]] = None
    # One per value with direct cost or a share, the largest total first.
    lines: Optional[list[AllocationStatement_lines]] = None
    # The month, as `2026-11`.
    month: Optional[str] = None
    # The months a statement can be read for, newest first.
    months: Optional[list[str]] = None
    # Only with `cloud`. Clouds with cost in the month that is in no figure, since their bill gives no amount for it in `currency`. Empty for a partial key.
    not_counted: Optional[list[AllocationStatement_notCounted]] = None
    # Whether the report holds any cost in the month.
    observed: Optional[bool] = None
    # Whether your key reads only its group's values. Then `tagged`, `untagged` and `shared` are null, and each shared cost has only its id and name.
    partial: Optional[bool] = None
    # This month: its cost runs to the month's end on the run rate.
    projected: Optional[bool] = None
    # What the shared costs took in all.
    shared: Optional[str] = None
    # The key's shared costs, in the order they pick rows.
    shared_costs: Optional[list[AllocationStatement_sharedCosts]] = None
    # Where the month's bill stands (docs/adr/0120). More values may be added in /v1: treat one you do not know as `preliminary`.
    state: Optional[str] = None
    # The cost whose rows carried a value of the key, whether or not a shared cost took it.
    tagged: Optional[str] = None
    # What the month cost, or for a partial key its lines' total. A decimal string, never rounded.
    total: Optional[str] = None
    # The untagged cost no shared cost took.
    untagged: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> AllocationStatement:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: AllocationStatement
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return AllocationStatement()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .allocation_statement_clouds import AllocationStatement_clouds
        from .allocation_statement_lines import AllocationStatement_lines
        from .allocation_statement_not_counted import AllocationStatement_notCounted
        from .allocation_statement_shared_costs import AllocationStatement_sharedCosts

        from .allocation_statement_clouds import AllocationStatement_clouds
        from .allocation_statement_lines import AllocationStatement_lines
        from .allocation_statement_not_counted import AllocationStatement_notCounted
        from .allocation_statement_shared_costs import AllocationStatement_sharedCosts

        fields: dict[str, Callable[[Any], None]] = {
            "clouds": lambda n : setattr(self, 'clouds', n.get_collection_of_object_values(AllocationStatement_clouds)),
            "currency": lambda n : setattr(self, 'currency', n.get_str_value()),
            "key": lambda n : setattr(self, 'key', n.get_str_value()),
            "keys": lambda n : setattr(self, 'keys', n.get_collection_of_primitive_values(str)),
            "lines": lambda n : setattr(self, 'lines', n.get_collection_of_object_values(AllocationStatement_lines)),
            "month": lambda n : setattr(self, 'month', n.get_str_value()),
            "months": lambda n : setattr(self, 'months', n.get_collection_of_primitive_values(str)),
            "notCounted": lambda n : setattr(self, 'not_counted', n.get_collection_of_object_values(AllocationStatement_notCounted)),
            "observed": lambda n : setattr(self, 'observed', n.get_bool_value()),
            "partial": lambda n : setattr(self, 'partial', n.get_bool_value()),
            "projected": lambda n : setattr(self, 'projected', n.get_bool_value()),
            "shared": lambda n : setattr(self, 'shared', n.get_str_value()),
            "sharedCosts": lambda n : setattr(self, 'shared_costs', n.get_collection_of_object_values(AllocationStatement_sharedCosts)),
            "state": lambda n : setattr(self, 'state', n.get_str_value()),
            "tagged": lambda n : setattr(self, 'tagged', n.get_str_value()),
            "total": lambda n : setattr(self, 'total', n.get_str_value()),
            "untagged": lambda n : setattr(self, 'untagged', n.get_str_value()),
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
        writer.write_collection_of_object_values("clouds", self.clouds)
        writer.write_str_value("currency", self.currency)
        writer.write_str_value("key", self.key)
        writer.write_collection_of_primitive_values("keys", self.keys)
        writer.write_collection_of_object_values("lines", self.lines)
        writer.write_str_value("month", self.month)
        writer.write_collection_of_primitive_values("months", self.months)
        writer.write_collection_of_object_values("notCounted", self.not_counted)
        writer.write_bool_value("observed", self.observed)
        writer.write_bool_value("partial", self.partial)
        writer.write_bool_value("projected", self.projected)
        writer.write_str_value("shared", self.shared)
        writer.write_collection_of_object_values("sharedCosts", self.shared_costs)
        writer.write_str_value("state", self.state)
        writer.write_str_value("tagged", self.tagged)
        writer.write_str_value("total", self.total)
        writer.write_str_value("untagged", self.untagged)
        writer.write_additional_data_value(self.additional_data)
    

