package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.ValuedEnum;
import java.util.Objects;

/**
 * What the figures come from: the rate the company&apos;s bill shows it pays, AWS&apos;s list price, or nothing.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public enum EstimateResourceEstimateBasis implements ValuedEnum {
    CompanyRate("company-rate"),
    ListPrice("list-price"),
    NotPriced("not-priced");
    public final String value;
    EstimateResourceEstimateBasis(final String value) {
        this.value = value;
    }
    @jakarta.annotation.Nonnull
    public String getValue() { return this.value; }
    @jakarta.annotation.Nullable
    public static EstimateResourceEstimateBasis forValue(@jakarta.annotation.Nonnull final String searchValue) {
        Objects.requireNonNull(searchValue);
        switch(searchValue) {
            case "company-rate": return CompanyRate;
            case "list-price": return ListPrice;
            case "not-priced": return NotPriced;
            default: return null;
        }
    }
}
