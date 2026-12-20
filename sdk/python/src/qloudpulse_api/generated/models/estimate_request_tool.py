from enum import Enum

class EstimateRequest_tool(str, Enum):
    Pulumi = "pulumi",
    Terraform = "terraform",
    Opentofu = "opentofu",

