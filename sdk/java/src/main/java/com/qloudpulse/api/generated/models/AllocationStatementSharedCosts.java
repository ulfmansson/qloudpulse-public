package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.AdditionalDataHolder;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
import java.util.UUID;
@jakarta.annotation.Generated("com.microsoft.kiota")
public class AllocationStatementSharedCosts implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * Everything it picked in the month.
     */
    private String amount;
    /**
     * The id property
     */
    private UUID id;
    /**
     * The name property
     */
    private String name;
    /**
     * What was not split because there was no one to give it to: all of it, or nothing.
     */
    private String notSplit;
    /**
     * How it is divided. More values may be added in /v1.
     */
    private String split;
    /**
     * Instantiates a new {@link AllocationStatementSharedCosts} and sets the default values.
     */
    public AllocationStatementSharedCosts() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link AllocationStatementSharedCosts}
     */
    @jakarta.annotation.Nonnull
    public static AllocationStatementSharedCosts createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new AllocationStatementSharedCosts();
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
     * Gets the amount property value. Everything it picked in the month.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getAmount() {
        return this.amount;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(5);
        deserializerMap.put("amount", (n) -> { this.setAmount(n.getStringValue()); });
        deserializerMap.put("id", (n) -> { this.setId(n.getUUIDValue()); });
        deserializerMap.put("name", (n) -> { this.setName(n.getStringValue()); });
        deserializerMap.put("notSplit", (n) -> { this.setNotSplit(n.getStringValue()); });
        deserializerMap.put("split", (n) -> { this.setSplit(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the id property value. The id property
     * @return a {@link UUID}
     */
    @jakarta.annotation.Nullable
    public UUID getId() {
        return this.id;
    }
    /**
     * Gets the name property value. The name property
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getName() {
        return this.name;
    }
    /**
     * Gets the notSplit property value. What was not split because there was no one to give it to: all of it, or nothing.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getNotSplit() {
        return this.notSplit;
    }
    /**
     * Gets the split property value. How it is divided. More values may be added in /v1.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getSplit() {
        return this.split;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeStringValue("amount", this.getAmount());
        writer.writeUUIDValue("id", this.getId());
        writer.writeStringValue("name", this.getName());
        writer.writeStringValue("notSplit", this.getNotSplit());
        writer.writeStringValue("split", this.getSplit());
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
     * Sets the amount property value. Everything it picked in the month.
     * @param value Value to set for the amount property.
     */
    public void setAmount(@jakarta.annotation.Nullable final String value) {
        this.amount = value;
    }
    /**
     * Sets the id property value. The id property
     * @param value Value to set for the id property.
     */
    public void setId(@jakarta.annotation.Nullable final UUID value) {
        this.id = value;
    }
    /**
     * Sets the name property value. The name property
     * @param value Value to set for the name property.
     */
    public void setName(@jakarta.annotation.Nullable final String value) {
        this.name = value;
    }
    /**
     * Sets the notSplit property value. What was not split because there was no one to give it to: all of it, or nothing.
     * @param value Value to set for the notSplit property.
     */
    public void setNotSplit(@jakarta.annotation.Nullable final String value) {
        this.notSplit = value;
    }
    /**
     * Sets the split property value. How it is divided. More values may be added in /v1.
     * @param value Value to set for the split property.
     */
    public void setSplit(@jakarta.annotation.Nullable final String value) {
        this.split = value;
    }
}
