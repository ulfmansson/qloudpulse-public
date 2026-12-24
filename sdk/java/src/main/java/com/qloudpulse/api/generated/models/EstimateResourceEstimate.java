package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
@jakarta.annotation.Generated("com.microsoft.kiota")
public class EstimateResourceEstimate implements Parsable {
    /**
     * For a share of other resources&apos; cost, such as an ECS service&apos;s share of the Auto Scaling groups it runs on: their keys, or inventory:&lt;region&gt;/&lt;capacity provider&gt; for a group another stack holds, found in the company&apos;s AWS inventory. Those resources&apos; own figures hold the cost already, so a total leaves this one out. Sent only when the request&apos;s features include allocations.
     */
    private java.util.List<String> allocatedFrom;
    /**
     * What the figures come from: the rate the company&apos;s bill shows it pays, AWS&apos;s list price, or nothing.
     */
    private EstimateResourceEstimateBasis basis;
    /**
     * The key property
     */
    private String key;
    /**
     * For an allocated figure, how the cost was divided.
     */
    private String method;
    /**
     * The monthlyAfter property
     */
    private Double monthlyAfter;
    /**
     * The monthlyBefore property
     */
    private Double monthlyBefore;
    /**
     * The notes property
     */
    private java.util.List<EstimateNote> notes;
    /**
     * For a resource that costs nothing of its own, such as a task definition, launch template or capacity provider: the keys of the priced resources whose figures hold its cost.
     */
    private java.util.List<String> pricedWith;
    /**
     * Why a resource is not priced, or what its figures leave out.
     */
    private String reason;
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link EstimateResourceEstimate}
     */
    @jakarta.annotation.Nonnull
    public static EstimateResourceEstimate createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new EstimateResourceEstimate();
    }
    /**
     * Gets the allocatedFrom property value. For a share of other resources&apos; cost, such as an ECS service&apos;s share of the Auto Scaling groups it runs on: their keys, or inventory:&lt;region&gt;/&lt;capacity provider&gt; for a group another stack holds, found in the company&apos;s AWS inventory. Those resources&apos; own figures hold the cost already, so a total leaves this one out. Sent only when the request&apos;s features include allocations.
     * @return a {@link java.util.List<String>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<String> getAllocatedFrom() {
        return this.allocatedFrom;
    }
    /**
     * Gets the basis property value. What the figures come from: the rate the company&apos;s bill shows it pays, AWS&apos;s list price, or nothing.
     * @return a {@link EstimateResourceEstimateBasis}
     */
    @jakarta.annotation.Nullable
    public EstimateResourceEstimateBasis getBasis() {
        return this.basis;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(9);
        deserializerMap.put("allocatedFrom", (n) -> { this.setAllocatedFrom(n.getCollectionOfPrimitiveValues(String.class)); });
        deserializerMap.put("basis", (n) -> { this.setBasis(n.getEnumValue(EstimateResourceEstimateBasis::forValue)); });
        deserializerMap.put("key", (n) -> { this.setKey(n.getStringValue()); });
        deserializerMap.put("method", (n) -> { this.setMethod(n.getStringValue()); });
        deserializerMap.put("monthlyAfter", (n) -> { this.setMonthlyAfter(n.getDoubleValue()); });
        deserializerMap.put("monthlyBefore", (n) -> { this.setMonthlyBefore(n.getDoubleValue()); });
        deserializerMap.put("notes", (n) -> { this.setNotes(n.getCollectionOfObjectValues(EstimateNote::createFromDiscriminatorValue)); });
        deserializerMap.put("pricedWith", (n) -> { this.setPricedWith(n.getCollectionOfPrimitiveValues(String.class)); });
        deserializerMap.put("reason", (n) -> { this.setReason(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the key property value. The key property
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getKey() {
        return this.key;
    }
    /**
     * Gets the method property value. For an allocated figure, how the cost was divided.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getMethod() {
        return this.method;
    }
    /**
     * Gets the monthlyAfter property value. The monthlyAfter property
     * @return a {@link Double}
     */
    @jakarta.annotation.Nullable
    public Double getMonthlyAfter() {
        return this.monthlyAfter;
    }
    /**
     * Gets the monthlyBefore property value. The monthlyBefore property
     * @return a {@link Double}
     */
    @jakarta.annotation.Nullable
    public Double getMonthlyBefore() {
        return this.monthlyBefore;
    }
    /**
     * Gets the notes property value. The notes property
     * @return a {@link java.util.List<EstimateNote>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<EstimateNote> getNotes() {
        return this.notes;
    }
    /**
     * Gets the pricedWith property value. For a resource that costs nothing of its own, such as a task definition, launch template or capacity provider: the keys of the priced resources whose figures hold its cost.
     * @return a {@link java.util.List<String>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<String> getPricedWith() {
        return this.pricedWith;
    }
    /**
     * Gets the reason property value. Why a resource is not priced, or what its figures leave out.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getReason() {
        return this.reason;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeCollectionOfPrimitiveValues("allocatedFrom", this.getAllocatedFrom());
        writer.writeEnumValue("basis", this.getBasis());
        writer.writeStringValue("key", this.getKey());
        writer.writeStringValue("method", this.getMethod());
        writer.writeDoubleValue("monthlyAfter", this.getMonthlyAfter());
        writer.writeDoubleValue("monthlyBefore", this.getMonthlyBefore());
        writer.writeCollectionOfObjectValues("notes", this.getNotes());
        writer.writeCollectionOfPrimitiveValues("pricedWith", this.getPricedWith());
        writer.writeStringValue("reason", this.getReason());
    }
    /**
     * Sets the allocatedFrom property value. For a share of other resources&apos; cost, such as an ECS service&apos;s share of the Auto Scaling groups it runs on: their keys, or inventory:&lt;region&gt;/&lt;capacity provider&gt; for a group another stack holds, found in the company&apos;s AWS inventory. Those resources&apos; own figures hold the cost already, so a total leaves this one out. Sent only when the request&apos;s features include allocations.
     * @param value Value to set for the allocatedFrom property.
     */
    public void setAllocatedFrom(@jakarta.annotation.Nullable final java.util.List<String> value) {
        this.allocatedFrom = value;
    }
    /**
     * Sets the basis property value. What the figures come from: the rate the company&apos;s bill shows it pays, AWS&apos;s list price, or nothing.
     * @param value Value to set for the basis property.
     */
    public void setBasis(@jakarta.annotation.Nullable final EstimateResourceEstimateBasis value) {
        this.basis = value;
    }
    /**
     * Sets the key property value. The key property
     * @param value Value to set for the key property.
     */
    public void setKey(@jakarta.annotation.Nullable final String value) {
        this.key = value;
    }
    /**
     * Sets the method property value. For an allocated figure, how the cost was divided.
     * @param value Value to set for the method property.
     */
    public void setMethod(@jakarta.annotation.Nullable final String value) {
        this.method = value;
    }
    /**
     * Sets the monthlyAfter property value. The monthlyAfter property
     * @param value Value to set for the monthlyAfter property.
     */
    public void setMonthlyAfter(@jakarta.annotation.Nullable final Double value) {
        this.monthlyAfter = value;
    }
    /**
     * Sets the monthlyBefore property value. The monthlyBefore property
     * @param value Value to set for the monthlyBefore property.
     */
    public void setMonthlyBefore(@jakarta.annotation.Nullable final Double value) {
        this.monthlyBefore = value;
    }
    /**
     * Sets the notes property value. The notes property
     * @param value Value to set for the notes property.
     */
    public void setNotes(@jakarta.annotation.Nullable final java.util.List<EstimateNote> value) {
        this.notes = value;
    }
    /**
     * Sets the pricedWith property value. For a resource that costs nothing of its own, such as a task definition, launch template or capacity provider: the keys of the priced resources whose figures hold its cost.
     * @param value Value to set for the pricedWith property.
     */
    public void setPricedWith(@jakarta.annotation.Nullable final java.util.List<String> value) {
        this.pricedWith = value;
    }
    /**
     * Sets the reason property value. Why a resource is not priced, or what its figures leave out.
     * @param value Value to set for the reason property.
     */
    public void setReason(@jakarta.annotation.Nullable final String value) {
        this.reason = value;
    }
}
