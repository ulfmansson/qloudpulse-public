package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.ValuedEnum;
import java.util.Objects;

/**
 * same: left as it is. Answered too, with the same figure before and after and no notes, so that the client can add up what the stack costs; a changed resource that refers to it is priced with it.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public enum EstimateResourceChangeChange implements ValuedEnum {
    Create("create"),
    Update("update"),
    Replace("replace"),
    Delete("delete"),
    Same("same");
    public final String value;
    EstimateResourceChangeChange(final String value) {
        this.value = value;
    }
    @jakarta.annotation.Nonnull
    public String getValue() { return this.value; }
    @jakarta.annotation.Nullable
    public static EstimateResourceChangeChange forValue(@jakarta.annotation.Nonnull final String searchValue) {
        Objects.requireNonNull(searchValue);
        switch(searchValue) {
            case "create": return Create;
            case "update": return Update;
            case "replace": return Replace;
            case "delete": return Delete;
            case "same": return Same;
            default: return null;
        }
    }
}
