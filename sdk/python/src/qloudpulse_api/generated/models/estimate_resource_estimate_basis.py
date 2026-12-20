from enum import Enum

class EstimateResourceEstimate_basis(str, Enum):
    CompanyRate = "company-rate",
    ListPrice = "list-price",
    NotPriced = "not-priced",

