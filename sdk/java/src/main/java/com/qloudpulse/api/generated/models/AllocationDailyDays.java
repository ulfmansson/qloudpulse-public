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
public class AllocationDailyDays implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * Whether the day&apos;s figures can still change: `final` once AWS has finalized the bill, `estimated` before, `run-rate` for days the bill does not hold yet. Null where the report does not say. More values may be added in /v1.
     */
    private String billStatus;
    /**
     * The day property
     */
    private LocalDate day;
    /**
     * The value&apos;s own cost that day that no shared cost took. A decimal string, never rounded.
     */
    private String direct;
    /**
     * Its share of the key&apos;s shared costs that day. A decimal string, never rounded.
     */
    private String shared;
    /**
     * A decimal string, never rounded.
     */
    private String total;
    /**
     * Instantiates a new {@link AllocationDailyDays} and sets the default values.
     */
    public AllocationDailyDays() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link AllocationDailyDays}
     */
    @jakarta.annotation.Nonnull
    public static AllocationDailyDays createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new AllocationDailyDays();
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
     * Gets the billStatus property value. Whether the day&apos;s figures can still change: `final` once AWS has finalized the bill, `estimated` before, `run-rate` for days the bill does not hold yet. Null where the report does not say. More values may be added in /v1.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getBillStatus() {
        return this.billStatus;
    }
    /**
     * Gets the day property value. The day property
     * @return a {@link LocalDate}
     */
    @jakarta.annotation.Nullable
    public LocalDate getDay() {
        return this.day;
    }
    /**
     * Gets the direct property value. The value&apos;s own cost that day that no shared cost took. A decimal string, never rounded.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getDirect() {
        return this.direct;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(5);
        deserializerMap.put("billStatus", (n) -> { this.setBillStatus(n.getStringValue()); });
        deserializerMap.put("day", (n) -> { this.setDay(n.getLocalDateValue()); });
        deserializerMap.put("direct", (n) -> { this.setDirect(n.getStringValue()); });
        deserializerMap.put("shared", (n) -> { this.setShared(n.getStringValue()); });
        deserializerMap.put("total", (n) -> { this.setTotal(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the shared property value. Its share of the key&apos;s shared costs that day. A decimal string, never rounded.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getShared() {
        return this.shared;
    }
    /**
     * Gets the total property value. A decimal string, never rounded.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getTotal() {
        return this.total;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeStringValue("billStatus", this.getBillStatus());
        writer.writeLocalDateValue("day", this.getDay());
        writer.writeStringValue("direct", this.getDirect());
        writer.writeStringValue("shared", this.getShared());
        writer.writeStringValue("total", this.getTotal());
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
     * Sets the billStatus property value. Whether the day&apos;s figures can still change: `final` once AWS has finalized the bill, `estimated` before, `run-rate` for days the bill does not hold yet. Null where the report does not say. More values may be added in /v1.
     * @param value Value to set for the billStatus property.
     */
    public void setBillStatus(@jakarta.annotation.Nullable final String value) {
        this.billStatus = value;
    }
    /**
     * Sets the day property value. The day property
     * @param value Value to set for the day property.
     */
    public void setDay(@jakarta.annotation.Nullable final LocalDate value) {
        this.day = value;
    }
    /**
     * Sets the direct property value. The value&apos;s own cost that day that no shared cost took. A decimal string, never rounded.
     * @param value Value to set for the direct property.
     */
    public void setDirect(@jakarta.annotation.Nullable final String value) {
        this.direct = value;
    }
    /**
     * Sets the shared property value. Its share of the key&apos;s shared costs that day. A decimal string, never rounded.
     * @param value Value to set for the shared property.
     */
    public void setShared(@jakarta.annotation.Nullable final String value) {
        this.shared = value;
    }
    /**
     * Sets the total property value. A decimal string, never rounded.
     * @param value Value to set for the total property.
     */
    public void setTotal(@jakarta.annotation.Nullable final String value) {
        this.total = value;
    }
}
