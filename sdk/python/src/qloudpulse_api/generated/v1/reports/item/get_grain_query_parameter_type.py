from enum import Enum

class GetGrainQueryParameterType(str, Enum):
    Hour = "hour",
    Day = "day",
    Week = "week",
    Month = "month",

