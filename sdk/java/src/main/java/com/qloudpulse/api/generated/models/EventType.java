package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.ValuedEnum;
import java.util.Objects;

/**
 * What kind of change. Without it, the source&apos;s kind. This list is what the route takes; it may take more in /v1, so a client that reads events back must expect types it does not know.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public enum EventType implements ValuedEnum {
    Release("release"),
    Deploy("deploy"),
    Incident("incident"),
    Config("config"),
    Other("other");
    public final String value;
    EventType(final String value) {
        this.value = value;
    }
    @jakarta.annotation.Nonnull
    public String getValue() { return this.value; }
    @jakarta.annotation.Nullable
    public static EventType forValue(@jakarta.annotation.Nonnull final String searchValue) {
        Objects.requireNonNull(searchValue);
        switch(searchValue) {
            case "release": return Release;
            case "deploy": return Deploy;
            case "incident": return Incident;
            case "config": return Config;
            case "other": return Other;
            default: return null;
        }
    }
}
