from enum import Enum

class ConnectionDetail_status(str, Enum):
    Receiving = "receiving",
    Waiting = "waiting",
    Failing = "failing",
    Checked = "checked",
    Unknown = "unknown",

