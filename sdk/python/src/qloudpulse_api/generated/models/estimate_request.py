from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .estimate_request_not_priced import EstimateRequest_notPriced
    from .estimate_request_tool import EstimateRequest_tool
    from .estimate_resource_change import EstimateResourceChange

@dataclass
class EstimateRequest(Parsable):
    # false (qloudpulse-stack estimate --no-store): price the change and keep nothing, no estimate, no page, no point in the stack's history, and the answer says stored: false (docs/adr/0140). Left out or true: kept, with the names and URNs sent, unless the company keeps nothing for every run. An endpoint from before 2026-11-21 ignores it and keeps the estimate: the answer then carries estimateId and no stored, which a client that sent false must refuse.
    store: Optional[bool] = True
    # Parts of the answer the client understands. allocations: it shows a figure marked allocatedFrom apart and leaves it out of its totals; without it, such a figure is given in the reason of a not-priced answer.
    features: Optional[list[str]] = None
    # Resource types in the change of the catalogue's providers but not in its types, with how many of each.
    not_priced: Optional[list[EstimateRequest_notPriced]] = None
    # The resources the change creates, updates, replaces or deletes, of the catalogue's types, and those it leaves the same: every one the preview lists (with --show-sames) or the plan lists (a plan lists every resource), so that the comment can give the whole stack's cost, or at least those a changed one refers to.
    resources: Optional[list[EstimateResourceChange]] = None
    # The project and stack, such as shop/prod, from the resources' URNs (docs/adr/0133), or, for a plan, which names no project or workspace, what the client was told the plan is of. The stacks page lists estimates by it.
    stack: Optional[str] = None
    # What the change was read from: `pulumi preview --json`, or a plan as `terraform show -json` or `tofu show -json` writes it. A request read from a plan is in the plan's names and shape, as the catalogue answered a question with the same tool: each type by its Terraform name, attributes and references in snake_case, and a block as the list the plan writes. The endpoint turns it into the catalogue's own names before it prices or keeps it.
    tool: Optional[EstimateRequest_tool] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> EstimateRequest:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: EstimateRequest
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return EstimateRequest()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .estimate_request_not_priced import EstimateRequest_notPriced
        from .estimate_request_tool import EstimateRequest_tool
        from .estimate_resource_change import EstimateResourceChange

        from .estimate_request_not_priced import EstimateRequest_notPriced
        from .estimate_request_tool import EstimateRequest_tool
        from .estimate_resource_change import EstimateResourceChange

        fields: dict[str, Callable[[Any], None]] = {
            "features": lambda n : setattr(self, 'features', n.get_collection_of_primitive_values(str)),
            "notPriced": lambda n : setattr(self, 'not_priced', n.get_collection_of_object_values(EstimateRequest_notPriced)),
            "resources": lambda n : setattr(self, 'resources', n.get_collection_of_object_values(EstimateResourceChange)),
            "stack": lambda n : setattr(self, 'stack', n.get_str_value()),
            "store": lambda n : setattr(self, 'store', n.get_bool_value()),
            "tool": lambda n : setattr(self, 'tool', n.get_enum_value(EstimateRequest_tool)),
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
        writer.write_collection_of_primitive_values("features", self.features)
        writer.write_collection_of_object_values("notPriced", self.not_priced)
        writer.write_collection_of_object_values("resources", self.resources)
        writer.write_str_value("stack", self.stack)
        writer.write_bool_value("store", self.store)
        writer.write_enum_value("tool", self.tool)
    

