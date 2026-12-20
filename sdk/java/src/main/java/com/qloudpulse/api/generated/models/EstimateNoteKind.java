package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.ValuedEnum;
import java.util.Objects;

/**
 * saving: a cheaper choice from the savings catalogue. usage: what an existing resource used. info: anything else.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public enum EstimateNoteKind implements ValuedEnum {
    Saving("saving"),
    Usage("usage"),
    Info("info");
    public final String value;
    EstimateNoteKind(final String value) {
        this.value = value;
    }
    @jakarta.annotation.Nonnull
    public String getValue() { return this.value; }
    @jakarta.annotation.Nullable
    public static EstimateNoteKind forValue(@jakarta.annotation.Nonnull final String searchValue) {
        Objects.requireNonNull(searchValue);
        switch(searchValue) {
            case "saving": return Saving;
            case "usage": return Usage;
            case "info": return Info;
            default: return null;
        }
    }
}
