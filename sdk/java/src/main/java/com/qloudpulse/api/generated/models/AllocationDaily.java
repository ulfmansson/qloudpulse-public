package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.AdditionalDataHolder;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.time.LocalDate;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
@jakarta.annotation.Generated("com.microsoft.kiota")
public class AllocationDaily implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * What every amount is in, as ISO 4217.
     */
    private String currency;
    /**
     * Each day the report holds in the window, oldest first.
     */
    private java.util.List<AllocationDailyDays> days;
    /**
     * The first day, as asked.
     */
    private LocalDate from;
    /**
     * The tag key read: the one asked for, or the default.
     */
    private String key;
    /**
     * The day after the last, as asked.
     */
    private LocalDate to;
    /**
     * The value read, as asked; `(untagged)` for the cost without one.
     */
    private String value;
    /**
     * Instantiates a new {@link AllocationDaily} and sets the default values.
     */
    public AllocationDaily() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link AllocationDaily}
     */
    @jakarta.annotation.Nonnull
    public static AllocationDaily createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new AllocationDaily();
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
     * Gets the currency property value. What every amount is in, as ISO 4217.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getCurrency() {
        return this.currency;
    }
    /**
     * Gets the days property value. Each day the report holds in the window, oldest first.
     * @return a {@link java.util.List<AllocationDailyDays>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<AllocationDailyDays> getDays() {
        return this.days;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(6);
        deserializerMap.put("currency", (n) -> { this.setCurrency(n.getStringValue()); });
        deserializerMap.put("days", (n) -> { this.setDays(n.getCollectionOfObjectValues(AllocationDailyDays::createFromDiscriminatorValue)); });
        deserializerMap.put("from", (n) -> { this.setFrom(n.getLocalDateValue()); });
        deserializerMap.put("key", (n) -> { this.setKey(n.getStringValue()); });
        deserializerMap.put("to", (n) -> { this.setTo(n.getLocalDateValue()); });
        deserializerMap.put("value", (n) -> { this.setValue(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the from property value. The first day, as asked.
     * @return a {@link LocalDate}
     */
    @jakarta.annotation.Nullable
    public LocalDate getFrom() {
        return this.from;
    }
    /**
     * Gets the key property value. The tag key read: the one asked for, or the default.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getKey() {
        return this.key;
    }
    /**
     * Gets the to property value. The day after the last, as asked.
     * @return a {@link LocalDate}
     */
    @jakarta.annotation.Nullable
    public LocalDate getTo() {
        return this.to;
    }
    /**
     * Gets the value property value. The value read, as asked; `(untagged)` for the cost without one.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getValue() {
        return this.value;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeStringValue("currency", this.getCurrency());
        writer.writeCollectionOfObjectValues("days", this.getDays());
        writer.writeLocalDateValue("from", this.getFrom());
        writer.writeStringValue("key", this.getKey());
        writer.writeLocalDateValue("to", this.getTo());
        writer.writeStringValue("value", this.getValue());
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
     * Sets the currency property value. What every amount is in, as ISO 4217.
     * @param value Value to set for the currency property.
     */
    public void setCurrency(@jakarta.annotation.Nullable final String value) {
        this.currency = value;
    }
    /**
     * Sets the days property value. Each day the report holds in the window, oldest first.
     * @param value Value to set for the days property.
     */
    public void setDays(@jakarta.annotation.Nullable final java.util.List<AllocationDailyDays> value) {
        this.days = value;
    }
    /**
     * Sets the from property value. The first day, as asked.
     * @param value Value to set for the from property.
     */
    public void setFrom(@jakarta.annotation.Nullable final LocalDate value) {
        this.from = value;
    }
    /**
     * Sets the key property value. The tag key read: the one asked for, or the default.
     * @param value Value to set for the key property.
     */
    public void setKey(@jakarta.annotation.Nullable final String value) {
        this.key = value;
    }
    /**
     * Sets the to property value. The day after the last, as asked.
     * @param value Value to set for the to property.
     */
    public void setTo(@jakarta.annotation.Nullable final LocalDate value) {
        this.to = value;
    }
    /**
     * Sets the value property value. The value read, as asked; `(untagged)` for the cost without one.
     * @param value Value to set for the value property.
     */
    public void setValue(@jakarta.annotation.Nullable final String value) {
        this.value = value;
    }
}
