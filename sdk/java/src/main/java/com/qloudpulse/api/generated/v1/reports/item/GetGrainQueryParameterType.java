package com.qloudpulse.api.generated.v1.reports.item;

import com.microsoft.kiota.serialization.ValuedEnum;
import java.util.Objects;

@jakarta.annotation.Generated("com.microsoft.kiota")
public enum GetGrainQueryParameterType implements ValuedEnum {
    Hour("hour"),
    Day("day"),
    Week("week"),
    Month("month");
    public final String value;
    GetGrainQueryParameterType(final String value) {
        this.value = value;
    }
    @jakarta.annotation.Nonnull
    public String getValue() { return this.value; }
    @jakarta.annotation.Nullable
    public static GetGrainQueryParameterType forValue(@jakarta.annotation.Nonnull final String searchValue) {
        Objects.requireNonNull(searchValue);
        switch(searchValue) {
            case "hour": return Hour;
            case "day": return Day;
            case "week": return Week;
            case "month": return Month;
            default: return null;
        }
    }
}
