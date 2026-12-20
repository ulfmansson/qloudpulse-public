package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.AdditionalDataHolder;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.time.LocalDate;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * The bill for a window, grouped by FOCUS columns.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class Costs implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * For each provider with rows in the window, the last day its bill holds within the filters and the key&apos;s accounts, whatever the window&apos;s end. A day after it has no figures yet.
     */
    private java.util.List<CostsComplete> complete;
    /**
     * The from property
     */
    private LocalDate from;
    /**
     * The grain property
     */
    private CostsGrain grain;
    /**
     * The columns grouped by, once each, without `BillingCurrency`, which every row has.
     */
    private java.util.List<CostsGroupBy> groupBy;
    /**
     * The rows property
     */
    private java.util.List<CostRow> rows;
    /**
     * The day after the last.
     */
    private LocalDate to;
    /**
     * More rows matched than `limit`: ask for a shorter window, fewer groups or a higher limit.
     */
    private Boolean truncated;
    /**
     * Instantiates a new {@link Costs} and sets the default values.
     */
    public Costs() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link Costs}
     */
    @jakarta.annotation.Nonnull
    public static Costs createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new Costs();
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
     * Gets the complete property value. For each provider with rows in the window, the last day its bill holds within the filters and the key&apos;s accounts, whatever the window&apos;s end. A day after it has no figures yet.
     * @return a {@link java.util.List<CostsComplete>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<CostsComplete> getComplete() {
        return this.complete;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(7);
        deserializerMap.put("complete", (n) -> { this.setComplete(n.getCollectionOfObjectValues(CostsComplete::createFromDiscriminatorValue)); });
        deserializerMap.put("from", (n) -> { this.setFrom(n.getLocalDateValue()); });
        deserializerMap.put("grain", (n) -> { this.setGrain(n.getEnumValue(CostsGrain::forValue)); });
        deserializerMap.put("groupBy", (n) -> { this.setGroupBy(n.getCollectionOfEnumValues(CostsGroupBy::forValue)); });
        deserializerMap.put("rows", (n) -> { this.setRows(n.getCollectionOfObjectValues(CostRow::createFromDiscriminatorValue)); });
        deserializerMap.put("to", (n) -> { this.setTo(n.getLocalDateValue()); });
        deserializerMap.put("truncated", (n) -> { this.setTruncated(n.getBooleanValue()); });
        return deserializerMap;
    }
    /**
     * Gets the from property value. The from property
     * @return a {@link LocalDate}
     */
    @jakarta.annotation.Nullable
    public LocalDate getFrom() {
        return this.from;
    }
    /**
     * Gets the grain property value. The grain property
     * @return a {@link CostsGrain}
     */
    @jakarta.annotation.Nullable
    public CostsGrain getGrain() {
        return this.grain;
    }
    /**
     * Gets the groupBy property value. The columns grouped by, once each, without `BillingCurrency`, which every row has.
     * @return a {@link java.util.List<CostsGroupBy>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<CostsGroupBy> getGroupBy() {
        return this.groupBy;
    }
    /**
     * Gets the rows property value. The rows property
     * @return a {@link java.util.List<CostRow>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<CostRow> getRows() {
        return this.rows;
    }
    /**
     * Gets the to property value. The day after the last.
     * @return a {@link LocalDate}
     */
    @jakarta.annotation.Nullable
    public LocalDate getTo() {
        return this.to;
    }
    /**
     * Gets the truncated property value. More rows matched than `limit`: ask for a shorter window, fewer groups or a higher limit.
     * @return a {@link Boolean}
     */
    @jakarta.annotation.Nullable
    public Boolean getTruncated() {
        return this.truncated;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeCollectionOfObjectValues("complete", this.getComplete());
        writer.writeLocalDateValue("from", this.getFrom());
        writer.writeEnumValue("grain", this.getGrain());
        writer.writeCollectionOfEnumValues("groupBy", this.getGroupBy());
        writer.writeCollectionOfObjectValues("rows", this.getRows());
        writer.writeLocalDateValue("to", this.getTo());
        writer.writeBooleanValue("truncated", this.getTruncated());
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
     * Sets the complete property value. For each provider with rows in the window, the last day its bill holds within the filters and the key&apos;s accounts, whatever the window&apos;s end. A day after it has no figures yet.
     * @param value Value to set for the complete property.
     */
    public void setComplete(@jakarta.annotation.Nullable final java.util.List<CostsComplete> value) {
        this.complete = value;
    }
    /**
     * Sets the from property value. The from property
     * @param value Value to set for the from property.
     */
    public void setFrom(@jakarta.annotation.Nullable final LocalDate value) {
        this.from = value;
    }
    /**
     * Sets the grain property value. The grain property
     * @param value Value to set for the grain property.
     */
    public void setGrain(@jakarta.annotation.Nullable final CostsGrain value) {
        this.grain = value;
    }
    /**
     * Sets the groupBy property value. The columns grouped by, once each, without `BillingCurrency`, which every row has.
     * @param value Value to set for the groupBy property.
     */
    public void setGroupBy(@jakarta.annotation.Nullable final java.util.List<CostsGroupBy> value) {
        this.groupBy = value;
    }
    /**
     * Sets the rows property value. The rows property
     * @param value Value to set for the rows property.
     */
    public void setRows(@jakarta.annotation.Nullable final java.util.List<CostRow> value) {
        this.rows = value;
    }
    /**
     * Sets the to property value. The day after the last.
     * @param value Value to set for the to property.
     */
    public void setTo(@jakarta.annotation.Nullable final LocalDate value) {
        this.to = value;
    }
    /**
     * Sets the truncated property value. More rows matched than `limit`: ask for a shorter window, fewer groups or a higher limit.
     * @param value Value to set for the truncated property.
     */
    public void setTruncated(@jakarta.annotation.Nullable final Boolean value) {
        this.truncated = value;
    }
}
