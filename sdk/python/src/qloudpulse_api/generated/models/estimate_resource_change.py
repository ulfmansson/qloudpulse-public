from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

if TYPE_CHECKING:
    from .estimate_resource_change_after import EstimateResourceChange_after
    from .estimate_resource_change_before import EstimateResourceChange_before
    from .estimate_resource_change_change import EstimateResourceChange_change
    from .estimate_resource_change_references import EstimateResourceChange_references

@dataclass
class EstimateResourceChange(Parsable):
    # The priced attributes after the change; null for a delete. One neither side's inputs set comes from the old state's outputs; for a resource left the same, from its outputs where its inputs leave one out.
    after: Optional[EstimateResourceChange_after] = None
    # The priced attributes before the change, from the old state's inputs, and its outputs where the inputs leave one out; null for a create.
    before: Optional[EstimateResourceChange_before] = None
    # same: left as it is. Answered too, with the same figure before and after and no notes, so that the client can add up what the stack costs; a changed resource that refers to it is priced with it.
    change: Optional[EstimateResourceChange_change] = None
    # r + the first 16 hex digits of the SHA-256 of the resource's Pulumi URN or, from a plan, of its address in the plan, such as module.db.aws_db_instance.main[0]. The answer names the resource by it.
    key: Optional[str] = None
    # What the resource is called: from a preview, the name its URN ends with, such as orders-db; from a plan, its address. Kept with the estimate and shown on its page and its stack's (docs/adr/0140). Left out by a client from before 2026-11-21, and with --no-store.
    name: Optional[str] = None
    # For each of the catalogue's references of this type, the key of the resource it names, such as an ECS service's task definition, or, for an attribute that is a list of resources, their keys in the order of its items, such as the capacity providers of an ECS service's capacityProviderStrategies (one key for each strategy, in the strategy's order; an endpoint from before 2026-11-19 takes single keys only).
    references: Optional[EstimateResourceChange_references] = None
    # The AWS region, the first of: the resource's own region, its provider's, --region, the stack's aws:region, AWS_REGION, AWS_DEFAULT_REGION, and the region of the AWS profile in use on the machine the client runs on. Null when none of them names one; such a resource cannot be priced.
    region: Optional[str] = None
    # The cloud ID of a resource that exists before the change. Sent only with --with-resource-ids.
    resource_id: Optional[str] = None
    # The Pulumi type token, such as aws:rds/instance:Instance, or, from a plan, the Terraform type, such as aws_db_instance.
    type: Optional[str] = None
    # Priced attributes whose value after the change is known only after apply, or is a secret. Their values are not sent. From a plan: only those the configuration sets from a value not yet known, or that the plan marks sensitive. An attribute the configuration leaves out and the provider fills in after apply is left out here too, as a preview's inputs leave it out, so that it is priced by AWS's default.
    unknown: Optional[list[str]] = None
    # The resource's Pulumi URN, whose SHA-256 the key starts. Kept beside the name (docs/adr/0140). Never from a plan, which has none.
    urn: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> EstimateResourceChange:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: EstimateResourceChange
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return EstimateResourceChange()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        from .estimate_resource_change_after import EstimateResourceChange_after
        from .estimate_resource_change_before import EstimateResourceChange_before
        from .estimate_resource_change_change import EstimateResourceChange_change
        from .estimate_resource_change_references import EstimateResourceChange_references

        from .estimate_resource_change_after import EstimateResourceChange_after
        from .estimate_resource_change_before import EstimateResourceChange_before
        from .estimate_resource_change_change import EstimateResourceChange_change
        from .estimate_resource_change_references import EstimateResourceChange_references

        fields: dict[str, Callable[[Any], None]] = {
            "after": lambda n : setattr(self, 'after', n.get_object_value(EstimateResourceChange_after)),
            "before": lambda n : setattr(self, 'before', n.get_object_value(EstimateResourceChange_before)),
            "change": lambda n : setattr(self, 'change', n.get_enum_value(EstimateResourceChange_change)),
            "key": lambda n : setattr(self, 'key', n.get_str_value()),
            "name": lambda n : setattr(self, 'name', n.get_str_value()),
            "references": lambda n : setattr(self, 'references', n.get_object_value(EstimateResourceChange_references)),
            "region": lambda n : setattr(self, 'region', n.get_str_value()),
            "resourceId": lambda n : setattr(self, 'resource_id', n.get_str_value()),
            "type": lambda n : setattr(self, 'type', n.get_str_value()),
            "unknown": lambda n : setattr(self, 'unknown', n.get_collection_of_primitive_values(str)),
            "urn": lambda n : setattr(self, 'urn', n.get_str_value()),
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
        writer.write_object_value("after", self.after)
        writer.write_object_value("before", self.before)
        writer.write_enum_value("change", self.change)
        writer.write_str_value("key", self.key)
        writer.write_str_value("name", self.name)
        writer.write_object_value("references", self.references)
        writer.write_str_value("region", self.region)
        writer.write_str_value("resourceId", self.resource_id)
        writer.write_str_value("type", self.type)
        writer.write_collection_of_primitive_values("unknown", self.unknown)
        writer.write_str_value("urn", self.urn)
    

