package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.AdditionalDataHolder;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * One period and group: the columns grouped by are present, the others are not.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class CostRow implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * What was billed, before discounts and commitments, as the bill holds it, never rounded.
     */
    private String billedCost;
    /**
     * The row&apos;s currency, ISO 4217; empty where the bill names none.
     */
    private String billingCurrency;
    /**
     * Present when grouped by it: the row&apos;s value, or null where the bill names none.
     */
    private String chargeCategory;
    /**
     * What it cost once discounts and commitments are applied; the billed cost where the bill gives no effective cost.
     */
    private String effectiveCost;
    /**
     * The day, `YYYY-MM-DD`, or with `grain=month` the month, `YYYY-MM`, in UTC.
     */
    private String period;
    /**
     * Present when grouped by `ProviderName`: the provider&apos;s key in the catalogue, as `/v1/connections` gives it (`aws`, `azure`, `google`, `digitalocean`, `datadog`, `anthropic`), for a `ProviderName` the bill holds: `AWS` and `Amazon Web Services` are `aws`, `Microsoft` and `Azure` are `azure`, `Google Cloud` is `google`, `DigitalOcean` is `digitalocean`, `Datadog` is `datadog`, `Anthropic` is `anthropic`. Null for a cloud the catalogue does not connect, such as one only an uploaded FOCUS file holds. A key added later is a new value, so read one you do not know as no key.
     */
    private String provider;
    /**
     * Present when grouped by it: the row&apos;s value, or null where the bill names none.
     */
    private String providerName;
    /**
     * Present when grouped by it: the row&apos;s value, or null where the bill names none.
     */
    private String regionId;
    /**
     * Present when grouped by it: the row&apos;s value, or null where the bill names none.
     */
    private String serviceName;
    /**
     * Present when grouped by it: the row&apos;s value, or null where the bill names none.
     */
    private String subAccountId;
    /**
     * Instantiates a new {@link CostRow} and sets the default values.
     */
    public CostRow() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link CostRow}
     */
    @jakarta.annotation.Nonnull
    public static CostRow createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new CostRow();
    }
    /**
     * Gets the AdditionalData property value. Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     * @return a {@link Map<String, Object>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, Object> getAdditionalData() {
        return this.additionalData;
    }
    /**
     * Gets the BilledCost property value. What was billed, before discounts and commitments, as the bill holds it, never rounded.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getBilledCost() {
        return this.billedCost;
    }
    /**
     * Gets the BillingCurrency property value. The row&apos;s currency, ISO 4217; empty where the bill names none.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getBillingCurrency() {
        return this.billingCurrency;
    }
    /**
     * Gets the ChargeCategory property value. Present when grouped by it: the row&apos;s value, or null where the bill names none.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getChargeCategory() {
        return this.chargeCategory;
    }
    /**
     * Gets the EffectiveCost property value. What it cost once discounts and commitments are applied; the billed cost where the bill gives no effective cost.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getEffectiveCost() {
        return this.effectiveCost;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(10);
        deserializerMap.put("BilledCost", (n) -> { this.setBilledCost(n.getStringValue()); });
        deserializerMap.put("BillingCurrency", (n) -> { this.setBillingCurrency(n.getStringValue()); });
        deserializerMap.put("ChargeCategory", (n) -> { this.setChargeCategory(n.getStringValue()); });
        deserializerMap.put("EffectiveCost", (n) -> { this.setEffectiveCost(n.getStringValue()); });
        deserializerMap.put("period", (n) -> { this.setPeriod(n.getStringValue()); });
        deserializerMap.put("provider", (n) -> { this.setProvider(n.getStringValue()); });
        deserializerMap.put("ProviderName", (n) -> { this.setProviderName(n.getStringValue()); });
        deserializerMap.put("RegionId", (n) -> { this.setRegionId(n.getStringValue()); });
        deserializerMap.put("ServiceName", (n) -> { this.setServiceName(n.getStringValue()); });
        deserializerMap.put("SubAccountId", (n) -> { this.setSubAccountId(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the period property value. The day, `YYYY-MM-DD`, or with `grain=month` the month, `YYYY-MM`, in UTC.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getPeriod() {
        return this.period;
    }
    /**
     * Gets the provider property value. Present when grouped by `ProviderName`: the provider&apos;s key in the catalogue, as `/v1/connections` gives it (`aws`, `azure`, `google`, `digitalocean`, `datadog`, `anthropic`), for a `ProviderName` the bill holds: `AWS` and `Amazon Web Services` are `aws`, `Microsoft` and `Azure` are `azure`, `Google Cloud` is `google`, `DigitalOcean` is `digitalocean`, `Datadog` is `datadog`, `Anthropic` is `anthropic`. Null for a cloud the catalogue does not connect, such as one only an uploaded FOCUS file holds. A key added later is a new value, so read one you do not know as no key.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getProvider() {
        return this.provider;
    }
    /**
     * Gets the ProviderName property value. Present when grouped by it: the row&apos;s value, or null where the bill names none.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getProviderName() {
        return this.providerName;
    }
    /**
     * Gets the RegionId property value. Present when grouped by it: the row&apos;s value, or null where the bill names none.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getRegionId() {
        return this.regionId;
    }
    /**
     * Gets the ServiceName property value. Present when grouped by it: the row&apos;s value, or null where the bill names none.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getServiceName() {
        return this.serviceName;
    }
    /**
     * Gets the SubAccountId property value. Present when grouped by it: the row&apos;s value, or null where the bill names none.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getSubAccountId() {
        return this.subAccountId;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeStringValue("BilledCost", this.getBilledCost());
        writer.writeStringValue("BillingCurrency", this.getBillingCurrency());
        writer.writeStringValue("ChargeCategory", this.getChargeCategory());
        writer.writeStringValue("EffectiveCost", this.getEffectiveCost());
        writer.writeStringValue("period", this.getPeriod());
        writer.writeStringValue("provider", this.getProvider());
        writer.writeStringValue("ProviderName", this.getProviderName());
        writer.writeStringValue("RegionId", this.getRegionId());
        writer.writeStringValue("ServiceName", this.getServiceName());
        writer.writeStringValue("SubAccountId", this.getSubAccountId());
        writer.writeAdditionalData(this.getAdditionalData());
    }
    /**
     * Sets the AdditionalData property value. Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     * @param value Value to set for the AdditionalData property.
     */
    public void setAdditionalData(@jakarta.annotation.Nullable final Map<String, Object> value) {
        this.additionalData = value;
    }
    /**
     * Sets the BilledCost property value. What was billed, before discounts and commitments, as the bill holds it, never rounded.
     * @param value Value to set for the BilledCost property.
     */
    public void setBilledCost(@jakarta.annotation.Nullable final String value) {
        this.billedCost = value;
    }
    /**
     * Sets the BillingCurrency property value. The row&apos;s currency, ISO 4217; empty where the bill names none.
     * @param value Value to set for the BillingCurrency property.
     */
    public void setBillingCurrency(@jakarta.annotation.Nullable final String value) {
        this.billingCurrency = value;
    }
    /**
     * Sets the ChargeCategory property value. Present when grouped by it: the row&apos;s value, or null where the bill names none.
     * @param value Value to set for the ChargeCategory property.
     */
    public void setChargeCategory(@jakarta.annotation.Nullable final String value) {
        this.chargeCategory = value;
    }
    /**
     * Sets the EffectiveCost property value. What it cost once discounts and commitments are applied; the billed cost where the bill gives no effective cost.
     * @param value Value to set for the EffectiveCost property.
     */
    public void setEffectiveCost(@jakarta.annotation.Nullable final String value) {
        this.effectiveCost = value;
    }
    /**
     * Sets the period property value. The day, `YYYY-MM-DD`, or with `grain=month` the month, `YYYY-MM`, in UTC.
     * @param value Value to set for the period property.
     */
    public void setPeriod(@jakarta.annotation.Nullable final String value) {
        this.period = value;
    }
    /**
     * Sets the provider property value. Present when grouped by `ProviderName`: the provider&apos;s key in the catalogue, as `/v1/connections` gives it (`aws`, `azure`, `google`, `digitalocean`, `datadog`, `anthropic`), for a `ProviderName` the bill holds: `AWS` and `Amazon Web Services` are `aws`, `Microsoft` and `Azure` are `azure`, `Google Cloud` is `google`, `DigitalOcean` is `digitalocean`, `Datadog` is `datadog`, `Anthropic` is `anthropic`. Null for a cloud the catalogue does not connect, such as one only an uploaded FOCUS file holds. A key added later is a new value, so read one you do not know as no key.
     * @param value Value to set for the provider property.
     */
    public void setProvider(@jakarta.annotation.Nullable final String value) {
        this.provider = value;
    }
    /**
     * Sets the ProviderName property value. Present when grouped by it: the row&apos;s value, or null where the bill names none.
     * @param value Value to set for the ProviderName property.
     */
    public void setProviderName(@jakarta.annotation.Nullable final String value) {
        this.providerName = value;
    }
    /**
     * Sets the RegionId property value. Present when grouped by it: the row&apos;s value, or null where the bill names none.
     * @param value Value to set for the RegionId property.
     */
    public void setRegionId(@jakarta.annotation.Nullable final String value) {
        this.regionId = value;
    }
    /**
     * Sets the ServiceName property value. Present when grouped by it: the row&apos;s value, or null where the bill names none.
     * @param value Value to set for the ServiceName property.
     */
    public void setServiceName(@jakarta.annotation.Nullable final String value) {
        this.serviceName = value;
    }
    /**
     * Sets the SubAccountId property value. Present when grouped by it: the row&apos;s value, or null where the bill names none.
     * @param value Value to set for the SubAccountId property.
     */
    public void setSubAccountId(@jakarta.annotation.Nullable final String value) {
        this.subAccountId = value;
    }
}
