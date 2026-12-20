from enum import Enum

class GetGroupByQueryParameterType(str, Enum):
    ProviderName = "ProviderName",
    ServiceName = "ServiceName",
    RegionId = "RegionId",
    SubAccountId = "SubAccountId",
    ChargeCategory = "ChargeCategory",
    BillingCurrency = "BillingCurrency",

