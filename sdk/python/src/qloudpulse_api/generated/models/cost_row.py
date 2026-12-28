from __future__ import annotations
from collections.abc import Callable
from dataclasses import dataclass, field
from kiota_abstractions.serialization import AdditionalDataHolder, Parsable, ParseNode, SerializationWriter
from typing import Any, Optional, TYPE_CHECKING, Union

@dataclass
class CostRow(AdditionalDataHolder, Parsable):
    """
    One period and group: the columns grouped by are present, the others are not.
    """
    # Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
    additional_data: dict[str, Any] = field(default_factory=dict)

    # What was billed, before discounts and commitments, as the bill holds it, never rounded.
    billed_cost: Optional[str] = None
    # The row's currency, ISO 4217; empty where the bill names none.
    billing_currency: Optional[str] = None
    # Present when grouped by it: the row's value, or null where the bill names none.
    charge_category: Optional[str] = None
    # What it cost once discounts and commitments are applied; the billed cost where the bill gives no effective cost.
    effective_cost: Optional[str] = None
    # The day, `YYYY-MM-DD`, or with `grain=month` the month, `YYYY-MM`, in UTC.
    period: Optional[str] = None
    # Present when grouped by `ProviderName`: the provider's key in the catalogue, as `/v1/connections` gives it (`aws`, `azure`, `google`, `digitalocean`, `datadog`, `anthropic`), for a `ProviderName` the bill holds: `AWS` and `Amazon Web Services` are `aws`, `Microsoft` and `Azure` are `azure`, `Google Cloud` is `google`, `DigitalOcean` is `digitalocean`, `Datadog` is `datadog`, `Anthropic` is `anthropic`. Null for a cloud the catalogue does not connect, such as one only an uploaded FOCUS file holds. A key added later is a new value, so read one you do not know as no key.
    provider: Optional[str] = None
    # Present when grouped by it: the row's value, or null where the bill names none.
    provider_name: Optional[str] = None
    # Present when grouped by it: the row's value, or null where the bill names none.
    region_id: Optional[str] = None
    # Present when grouped by it: the row's value, or null where the bill names none.
    service_name: Optional[str] = None
    # Present when grouped by it: the row's value, or null where the bill names none.
    sub_account_id: Optional[str] = None
    
    @staticmethod
    def create_from_discriminator_value(parse_node: ParseNode) -> CostRow:
        """
        Creates a new instance of the appropriate class based on discriminator value
        param parse_node: The parse node to use to read the discriminator value and create the object
        Returns: CostRow
        """
        if parse_node is None:
            raise TypeError("parse_node cannot be null.")
        return CostRow()
    
    def get_field_deserializers(self,) -> dict[str, Callable[[ParseNode], None]]:
        """
        The deserialization information for the current model
        Returns: dict[str, Callable[[ParseNode], None]]
        """
        fields: dict[str, Callable[[Any], None]] = {
            "BilledCost": lambda n : setattr(self, 'billed_cost', n.get_str_value()),
            "BillingCurrency": lambda n : setattr(self, 'billing_currency', n.get_str_value()),
            "ChargeCategory": lambda n : setattr(self, 'charge_category', n.get_str_value()),
            "EffectiveCost": lambda n : setattr(self, 'effective_cost', n.get_str_value()),
            "period": lambda n : setattr(self, 'period', n.get_str_value()),
            "provider": lambda n : setattr(self, 'provider', n.get_str_value()),
            "ProviderName": lambda n : setattr(self, 'provider_name', n.get_str_value()),
            "RegionId": lambda n : setattr(self, 'region_id', n.get_str_value()),
            "ServiceName": lambda n : setattr(self, 'service_name', n.get_str_value()),
            "SubAccountId": lambda n : setattr(self, 'sub_account_id', n.get_str_value()),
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
        writer.write_str_value("BilledCost", self.billed_cost)
        writer.write_str_value("BillingCurrency", self.billing_currency)
        writer.write_str_value("ChargeCategory", self.charge_category)
        writer.write_str_value("EffectiveCost", self.effective_cost)
        writer.write_str_value("period", self.period)
        writer.write_str_value("provider", self.provider)
        writer.write_str_value("ProviderName", self.provider_name)
        writer.write_str_value("RegionId", self.region_id)
        writer.write_str_value("ServiceName", self.service_name)
        writer.write_str_value("SubAccountId", self.sub_account_id)
        writer.write_additional_data_value(self.additional_data)
    

