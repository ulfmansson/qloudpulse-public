from enum import Enum

class Costs_groupBy(str, Enum):
    ProviderName = "ProviderName",
    ServiceName = "ServiceName",
    RegionId = "RegionId",
    SubAccountId = "SubAccountId",
    ChargeCategory = "ChargeCategory",

