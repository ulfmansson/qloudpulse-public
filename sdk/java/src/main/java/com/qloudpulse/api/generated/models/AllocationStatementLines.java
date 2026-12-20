package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.AdditionalDataHolder;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
@jakarta.annotation.Generated("com.microsoft.kiota")
public class AllocationStatementLines implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * A decimal string, never rounded.
     */
    private String direct;
    /**
     * Its share of each shared cost, by the shared cost&apos;s id: only those that gave it one.
     */
    private AllocationStatementLinesShares shares;
    /**
     * A decimal string, never rounded.
     */
    private String total;
    /**
     * The value property
     */
    private String value;
    /**
     * Instantiates a new {@link AllocationStatementLines} and sets the default values.
     */
    public AllocationStatementLines() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link AllocationStatementLines}
     */
    @jakarta.annotation.Nonnull
    public static AllocationStatementLines createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new AllocationStatementLines();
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
     * Gets the direct property value. A decimal string, never rounded.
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
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(4);
        deserializerMap.put("direct", (n) -> { this.setDirect(n.getStringValue()); });
        deserializerMap.put("shares", (n) -> { this.setShares(n.getObjectValue(AllocationStatementLinesShares::createFromDiscriminatorValue)); });
        deserializerMap.put("total", (n) -> { this.setTotal(n.getStringValue()); });
        deserializerMap.put("value", (n) -> { this.setValue(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the shares property value. Its share of each shared cost, by the shared cost&apos;s id: only those that gave it one.
     * @return a {@link AllocationStatementLinesShares}
     */
    @jakarta.annotation.Nullable
    public AllocationStatementLinesShares getShares() {
        return this.shares;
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
     * Gets the value property value. The value property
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
        writer.writeStringValue("direct", this.getDirect());
        writer.writeObjectValue("shares", this.getShares());
        writer.writeStringValue("total", this.getTotal());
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
     * Sets the direct property value. A decimal string, never rounded.
     * @param value Value to set for the direct property.
     */
    public void setDirect(@jakarta.annotation.Nullable final String value) {
        this.direct = value;
    }
    /**
     * Sets the shares property value. Its share of each shared cost, by the shared cost&apos;s id: only those that gave it one.
     * @param value Value to set for the shares property.
     */
    public void setShares(@jakarta.annotation.Nullable final AllocationStatementLinesShares value) {
        this.shares = value;
    }
    /**
     * Sets the total property value. A decimal string, never rounded.
     * @param value Value to set for the total property.
     */
    public void setTotal(@jakarta.annotation.Nullable final String value) {
        this.total = value;
    }
    /**
     * Sets the value property value. The value property
     * @param value Value to set for the value property.
     */
    public void setValue(@jakarta.annotation.Nullable final String value) {
        this.value = value;
    }
}
