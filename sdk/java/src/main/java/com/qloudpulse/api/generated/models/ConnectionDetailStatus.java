package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.ValuedEnum;
import java.util.Objects;

/**
 * `receiving`: its data is arriving. `waiting`: connected, its first data not in yet. `failing`: see `problem`. `checked`: a connection read with a key, whose key passed its latest check; nothing records when its data last arrived. `unknown`: what would tell could not be read just now. A word a later version adds reads as `unknown`.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public enum ConnectionDetailStatus implements ValuedEnum {
    Receiving("receiving"),
    Waiting("waiting"),
    Failing("failing"),
    Checked("checked"),
    Unknown("unknown");
    public final String value;
    ConnectionDetailStatus(final String value) {
        this.value = value;
    }
    @jakarta.annotation.Nonnull
    public String getValue() { return this.value; }
    @jakarta.annotation.Nullable
    public static ConnectionDetailStatus forValue(@jakarta.annotation.Nonnull final String searchValue) {
        Objects.requireNonNull(searchValue);
        switch(searchValue) {
            case "receiving": return Receiving;
            case "waiting": return Waiting;
            case "failing": return Failing;
            case "checked": return Checked;
            case "unknown": return Unknown;
            default: return null;
        }
    }
}
