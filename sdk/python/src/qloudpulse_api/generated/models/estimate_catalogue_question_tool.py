from enum import Enum

class EstimateCatalogueQuestion_tool(str, Enum):
    Pulumi = "pulumi",
    Terraform = "terraform",
    Opentofu = "opentofu",

