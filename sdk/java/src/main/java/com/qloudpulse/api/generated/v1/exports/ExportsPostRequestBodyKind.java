package com.qloudpulse.api.generated.v1.exports;

import com.microsoft.kiota.serialization.ValuedEnum;
import java.util.Objects;

/**
 * `focus`: the bill as FOCUS 1.0. `everything`: all of it, as a zip.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public enum ExportsPostRequestBodyKind implements ValuedEnum {
    Focus("focus"),
    Everything("everything");
    public final String value;
    ExportsPostRequestBodyKind(final String value) {
        this.value = value;
    }
    @jakarta.annotation.Nonnull
    public String getValue() { return this.value; }
    @jakarta.annotation.Nullable
    public static ExportsPostRequestBodyKind forValue(@jakarta.annotation.Nonnull final String searchValue) {
        Objects.requireNonNull(searchValue);
        switch(searchValue) {
            case "focus": return Focus;
            case "everything": return Everything;
            default: return null;
        }
    }
}
