package com.qloudpulse.api.generated.v1.costs;

import com.microsoft.kiota.serialization.ValuedEnum;
import java.util.Objects;

@jakarta.annotation.Generated("com.microsoft.kiota")
public enum GetGroupByQueryParameterType implements ValuedEnum {
    ProviderName("ProviderName"),
    ServiceName("ServiceName"),
    RegionId("RegionId"),
    SubAccountId("SubAccountId"),
    ChargeCategory("ChargeCategory"),
    BillingCurrency("BillingCurrency");
    public final String value;
    GetGroupByQueryParameterType(final String value) {
        this.value = value;
    }
    @jakarta.annotation.Nonnull
    public String getValue() { return this.value; }
    @jakarta.annotation.Nullable
    public static GetGroupByQueryParameterType forValue(@jakarta.annotation.Nonnull final String searchValue) {
        Objects.requireNonNull(searchValue);
        switch(searchValue) {
            case "ProviderName": return ProviderName;
            case "ServiceName": return ServiceName;
            case "RegionId": return RegionId;
            case "SubAccountId": return SubAccountId;
            case "ChargeCategory": return ChargeCategory;
            case "BillingCurrency": return BillingCurrency;
            default: return null;
        }
    }
}
