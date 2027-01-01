package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.AdditionalDataHolder;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
@jakarta.annotation.Generated("com.microsoft.kiota")
public class AllocationStatement implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * Only with `cloud`. The clouds with cost in the month; for a partial key, those its values have cost of their own on. Their `untagged` adds up to the statement&apos;s.
     */
    private java.util.List<AllocationStatementClouds> clouds;
    /**
     * What every amount is in, as ISO 4217.
     */
    private String currency;
    /**
     * The tag key read: the one asked for, or the default. Null when your bill holds no tag key yet.
     */
    private String key;
    /**
     * The tag keys a statement can be read for.
     */
    private java.util.List<String> keys;
    /**
     * One per value with direct cost or a share, the largest total first.
     */
    private java.util.List<AllocationStatementLines> lines;
    /**
     * The month, as `2026-11`.
     */
    private String month;
    /**
     * The months a statement can be read for, newest first.
     */
    private java.util.List<String> months;
    /**
     * Only with `cloud`. Clouds with cost in the month that is in no figure, since their bill gives no amount for it in `currency`. Empty for a partial key.
     */
    private java.util.List<AllocationStatementNotCounted> notCounted;
    /**
     * Whether the report holds any cost in the month.
     */
    private Boolean observed;
    /**
     * Whether your key reads only its group&apos;s values. Then `tagged`, `untagged` and `shared` are null, and each shared cost has only its id and name.
     */
    private Boolean partial;
    /**
     * This month: its cost runs to the month&apos;s end on the run rate.
     */
    private Boolean projected;
    /**
     * What the shared costs took in all.
     */
    private String shared;
    /**
     * The key&apos;s shared costs, in the order they pick rows.
     */
    private java.util.List<AllocationStatementSharedCosts> sharedCosts;
    /**
     * Where the month&apos;s bill stands (docs/adr/0120). More values may be added in /v1: treat one you do not know as `preliminary`.
     */
    private String state;
    /**
     * The cost whose rows carried a value of the key, whether or not a shared cost took it.
     */
    private String tagged;
    /**
     * What the month cost, or for a partial key its lines&apos; total. A decimal string, never rounded.
     */
    private String total;
    /**
     * The untagged cost no shared cost took.
     */
    private String untagged;
    /**
     * Instantiates a new {@link AllocationStatement} and sets the default values.
     */
    public AllocationStatement() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link AllocationStatement}
     */
    @jakarta.annotation.Nonnull
    public static AllocationStatement createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new AllocationStatement();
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
     * Gets the clouds property value. Only with `cloud`. The clouds with cost in the month; for a partial key, those its values have cost of their own on. Their `untagged` adds up to the statement&apos;s.
     * @return a {@link java.util.List<AllocationStatementClouds>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<AllocationStatementClouds> getClouds() {
        return this.clouds;
    }
    /**
     * Gets the currency property value. What every amount is in, as ISO 4217.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getCurrency() {
        return this.currency;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(17);
        deserializerMap.put("clouds", (n) -> { this.setClouds(n.getCollectionOfObjectValues(AllocationStatementClouds::createFromDiscriminatorValue)); });
        deserializerMap.put("currency", (n) -> { this.setCurrency(n.getStringValue()); });
        deserializerMap.put("key", (n) -> { this.setKey(n.getStringValue()); });
        deserializerMap.put("keys", (n) -> { this.setKeys(n.getCollectionOfPrimitiveValues(String.class)); });
        deserializerMap.put("lines", (n) -> { this.setLines(n.getCollectionOfObjectValues(AllocationStatementLines::createFromDiscriminatorValue)); });
        deserializerMap.put("month", (n) -> { this.setMonth(n.getStringValue()); });
        deserializerMap.put("months", (n) -> { this.setMonths(n.getCollectionOfPrimitiveValues(String.class)); });
        deserializerMap.put("notCounted", (n) -> { this.setNotCounted(n.getCollectionOfObjectValues(AllocationStatementNotCounted::createFromDiscriminatorValue)); });
        deserializerMap.put("observed", (n) -> { this.setObserved(n.getBooleanValue()); });
        deserializerMap.put("partial", (n) -> { this.setPartial(n.getBooleanValue()); });
        deserializerMap.put("projected", (n) -> { this.setProjected(n.getBooleanValue()); });
        deserializerMap.put("shared", (n) -> { this.setShared(n.getStringValue()); });
        deserializerMap.put("sharedCosts", (n) -> { this.setSharedCosts(n.getCollectionOfObjectValues(AllocationStatementSharedCosts::createFromDiscriminatorValue)); });
        deserializerMap.put("state", (n) -> { this.setState(n.getStringValue()); });
        deserializerMap.put("tagged", (n) -> { this.setTagged(n.getStringValue()); });
        deserializerMap.put("total", (n) -> { this.setTotal(n.getStringValue()); });
        deserializerMap.put("untagged", (n) -> { this.setUntagged(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the key property value. The tag key read: the one asked for, or the default. Null when your bill holds no tag key yet.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getKey() {
        return this.key;
    }
    /**
     * Gets the keys property value. The tag keys a statement can be read for.
     * @return a {@link java.util.List<String>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<String> getKeys() {
        return this.keys;
    }
    /**
     * Gets the lines property value. One per value with direct cost or a share, the largest total first.
     * @return a {@link java.util.List<AllocationStatementLines>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<AllocationStatementLines> getLines() {
        return this.lines;
    }
    /**
     * Gets the month property value. The month, as `2026-11`.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getMonth() {
        return this.month;
    }
    /**
     * Gets the months property value. The months a statement can be read for, newest first.
     * @return a {@link java.util.List<String>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<String> getMonths() {
        return this.months;
    }
    /**
     * Gets the notCounted property value. Only with `cloud`. Clouds with cost in the month that is in no figure, since their bill gives no amount for it in `currency`. Empty for a partial key.
     * @return a {@link java.util.List<AllocationStatementNotCounted>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<AllocationStatementNotCounted> getNotCounted() {
        return this.notCounted;
    }
    /**
     * Gets the observed property value. Whether the report holds any cost in the month.
     * @return a {@link Boolean}
     */
    @jakarta.annotation.Nullable
    public Boolean getObserved() {
        return this.observed;
    }
    /**
     * Gets the partial property value. Whether your key reads only its group&apos;s values. Then `tagged`, `untagged` and `shared` are null, and each shared cost has only its id and name.
     * @return a {@link Boolean}
     */
    @jakarta.annotation.Nullable
    public Boolean getPartial() {
        return this.partial;
    }
    /**
     * Gets the projected property value. This month: its cost runs to the month&apos;s end on the run rate.
     * @return a {@link Boolean}
     */
    @jakarta.annotation.Nullable
    public Boolean getProjected() {
        return this.projected;
    }
    /**
     * Gets the shared property value. What the shared costs took in all.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getShared() {
        return this.shared;
    }
    /**
     * Gets the sharedCosts property value. The key&apos;s shared costs, in the order they pick rows.
     * @return a {@link java.util.List<AllocationStatementSharedCosts>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<AllocationStatementSharedCosts> getSharedCosts() {
        return this.sharedCosts;
    }
    /**
     * Gets the state property value. Where the month&apos;s bill stands (docs/adr/0120). More values may be added in /v1: treat one you do not know as `preliminary`.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getState() {
        return this.state;
    }
    /**
     * Gets the tagged property value. The cost whose rows carried a value of the key, whether or not a shared cost took it.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getTagged() {
        return this.tagged;
    }
    /**
     * Gets the total property value. What the month cost, or for a partial key its lines&apos; total. A decimal string, never rounded.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getTotal() {
        return this.total;
    }
    /**
     * Gets the untagged property value. The untagged cost no shared cost took.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getUntagged() {
        return this.untagged;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeCollectionOfObjectValues("clouds", this.getClouds());
        writer.writeStringValue("currency", this.getCurrency());
        writer.writeStringValue("key", this.getKey());
        writer.writeCollectionOfPrimitiveValues("keys", this.getKeys());
        writer.writeCollectionOfObjectValues("lines", this.getLines());
        writer.writeStringValue("month", this.getMonth());
        writer.writeCollectionOfPrimitiveValues("months", this.getMonths());
        writer.writeCollectionOfObjectValues("notCounted", this.getNotCounted());
        writer.writeBooleanValue("observed", this.getObserved());
        writer.writeBooleanValue("partial", this.getPartial());
        writer.writeBooleanValue("projected", this.getProjected());
        writer.writeStringValue("shared", this.getShared());
        writer.writeCollectionOfObjectValues("sharedCosts", this.getSharedCosts());
        writer.writeStringValue("state", this.getState());
        writer.writeStringValue("tagged", this.getTagged());
        writer.writeStringValue("total", this.getTotal());
        writer.writeStringValue("untagged", this.getUntagged());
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
     * Sets the clouds property value. Only with `cloud`. The clouds with cost in the month; for a partial key, those its values have cost of their own on. Their `untagged` adds up to the statement&apos;s.
     * @param value Value to set for the clouds property.
     */
    public void setClouds(@jakarta.annotation.Nullable final java.util.List<AllocationStatementClouds> value) {
        this.clouds = value;
    }
    /**
     * Sets the currency property value. What every amount is in, as ISO 4217.
     * @param value Value to set for the currency property.
     */
    public void setCurrency(@jakarta.annotation.Nullable final String value) {
        this.currency = value;
    }
    /**
     * Sets the key property value. The tag key read: the one asked for, or the default. Null when your bill holds no tag key yet.
     * @param value Value to set for the key property.
     */
    public void setKey(@jakarta.annotation.Nullable final String value) {
        this.key = value;
    }
    /**
     * Sets the keys property value. The tag keys a statement can be read for.
     * @param value Value to set for the keys property.
     */
    public void setKeys(@jakarta.annotation.Nullable final java.util.List<String> value) {
        this.keys = value;
    }
    /**
     * Sets the lines property value. One per value with direct cost or a share, the largest total first.
     * @param value Value to set for the lines property.
     */
    public void setLines(@jakarta.annotation.Nullable final java.util.List<AllocationStatementLines> value) {
        this.lines = value;
    }
    /**
     * Sets the month property value. The month, as `2026-11`.
     * @param value Value to set for the month property.
     */
    public void setMonth(@jakarta.annotation.Nullable final String value) {
        this.month = value;
    }
    /**
     * Sets the months property value. The months a statement can be read for, newest first.
     * @param value Value to set for the months property.
     */
    public void setMonths(@jakarta.annotation.Nullable final java.util.List<String> value) {
        this.months = value;
    }
    /**
     * Sets the notCounted property value. Only with `cloud`. Clouds with cost in the month that is in no figure, since their bill gives no amount for it in `currency`. Empty for a partial key.
     * @param value Value to set for the notCounted property.
     */
    public void setNotCounted(@jakarta.annotation.Nullable final java.util.List<AllocationStatementNotCounted> value) {
        this.notCounted = value;
    }
    /**
     * Sets the observed property value. Whether the report holds any cost in the month.
     * @param value Value to set for the observed property.
     */
    public void setObserved(@jakarta.annotation.Nullable final Boolean value) {
        this.observed = value;
    }
    /**
     * Sets the partial property value. Whether your key reads only its group&apos;s values. Then `tagged`, `untagged` and `shared` are null, and each shared cost has only its id and name.
     * @param value Value to set for the partial property.
     */
    public void setPartial(@jakarta.annotation.Nullable final Boolean value) {
        this.partial = value;
    }
    /**
     * Sets the projected property value. This month: its cost runs to the month&apos;s end on the run rate.
     * @param value Value to set for the projected property.
     */
    public void setProjected(@jakarta.annotation.Nullable final Boolean value) {
        this.projected = value;
    }
    /**
     * Sets the shared property value. What the shared costs took in all.
     * @param value Value to set for the shared property.
     */
    public void setShared(@jakarta.annotation.Nullable final String value) {
        this.shared = value;
    }
    /**
     * Sets the sharedCosts property value. The key&apos;s shared costs, in the order they pick rows.
     * @param value Value to set for the sharedCosts property.
     */
    public void setSharedCosts(@jakarta.annotation.Nullable final java.util.List<AllocationStatementSharedCosts> value) {
        this.sharedCosts = value;
    }
    /**
     * Sets the state property value. Where the month&apos;s bill stands (docs/adr/0120). More values may be added in /v1: treat one you do not know as `preliminary`.
     * @param value Value to set for the state property.
     */
    public void setState(@jakarta.annotation.Nullable final String value) {
        this.state = value;
    }
    /**
     * Sets the tagged property value. The cost whose rows carried a value of the key, whether or not a shared cost took it.
     * @param value Value to set for the tagged property.
     */
    public void setTagged(@jakarta.annotation.Nullable final String value) {
        this.tagged = value;
    }
    /**
     * Sets the total property value. What the month cost, or for a partial key its lines&apos; total. A decimal string, never rounded.
     * @param value Value to set for the total property.
     */
    public void setTotal(@jakarta.annotation.Nullable final String value) {
        this.total = value;
    }
    /**
     * Sets the untagged property value. The untagged cost no shared cost took.
     * @param value Value to set for the untagged property.
     */
    public void setUntagged(@jakarta.annotation.Nullable final String value) {
        this.untagged = value;
    }
}
