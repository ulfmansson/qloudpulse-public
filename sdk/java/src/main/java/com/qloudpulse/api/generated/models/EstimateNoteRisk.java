package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.ValuedEnum;
import java.util.Objects;

/**
 * The recommendation type&apos;s risk (docs/adr/0116).
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public enum EstimateNoteRisk implements ValuedEnum {
    Low("low"),
    Medium("medium"),
    High("high");
    public final String value;
    EstimateNoteRisk(final String value) {
        this.value = value;
    }
    @jakarta.annotation.Nonnull
    public String getValue() { return this.value; }
    @jakarta.annotation.Nullable
    public static EstimateNoteRisk forValue(@jakarta.annotation.Nonnull final String searchValue) {
        Objects.requireNonNull(searchValue);
        switch(searchValue) {
            case "low": return Low;
            case "medium": return Medium;
            case "high": return High;
            default: return null;
        }
    }
}
