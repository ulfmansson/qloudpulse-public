from enum import Enum

class Event_type(str, Enum):
    Release = "release",
    Deploy = "deploy",
    Incident = "incident",
    Config = "config",
    Other = "other",

