from enum import Enum

class EstimateResourceChange_change(str, Enum):
    Create = "create",
    Update = "update",
    Replace = "replace",
    Delete = "delete",
    Same = "same",

