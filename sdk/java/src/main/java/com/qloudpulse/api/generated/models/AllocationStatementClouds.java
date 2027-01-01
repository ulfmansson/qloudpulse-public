package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.AdditionalDataHolder;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
@jakarta.annotation.Generated("com.microsoft.kiota")
public class AllocationStatementClouds implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * As its bill names it, as in `GET /v1/costs`: `AWS`, `Microsoft`.
     */
    private String provider;
    /**
     * Where its own bill of the month stands. More values may be added in /v1: treat one you do not know as `preliminary`.
     */
    private String state;
    /**
     * Whether any of its cost carries a value of the key. False when its bill has no tags: then all of its cost is untagged.
     */
    private Boolean tagged;
    /**
     * Its untagged cost no shared cost took. A decimal string, never rounded. Null for a partial key.
     */
    private String untagged;
    /**
     * Instantiates a new {@link AllocationStatementClouds} and sets the default values.
     */
    public AllocationStatementClouds() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link AllocationStatementClouds}
     */
    @jakarta.annotation.Nonnull
    public static AllocationStatementClouds createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new AllocationStatementClouds();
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
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(4);
        deserializerMap.put("provider", (n) -> { this.setProvider(n.getStringValue()); });
        deserializerMap.put("state", (n) -> { this.setState(n.getStringValue()); });
        deserializerMap.put("tagged", (n) -> { this.setTagged(n.getBooleanValue()); });
        deserializerMap.put("untagged", (n) -> { this.setUntagged(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the provider property value. As its bill names it, as in `GET /v1/costs`: `AWS`, `Microsoft`.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getProvider() {
        return this.provider;
    }
    /**
     * Gets the state property value. Where its own bill of the month stands. More values may be added in /v1: treat one you do not know as `preliminary`.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getState() {
        return this.state;
    }
    /**
     * Gets the tagged property value. Whether any of its cost carries a value of the key. False when its bill has no tags: then all of its cost is untagged.
     * @return a {@link Boolean}
     */
    @jakarta.annotation.Nullable
    public Boolean getTagged() {
        return this.tagged;
    }
    /**
     * Gets the untagged property value. Its untagged cost no shared cost took. A decimal string, never rounded. Null for a partial key.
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
        writer.writeStringValue("provider", this.getProvider());
        writer.writeStringValue("state", this.getState());
        writer.writeBooleanValue("tagged", this.getTagged());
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
     * Sets the provider property value. As its bill names it, as in `GET /v1/costs`: `AWS`, `Microsoft`.
     * @param value Value to set for the provider property.
     */
    public void setProvider(@jakarta.annotation.Nullable final String value) {
        this.provider = value;
    }
    /**
     * Sets the state property value. Where its own bill of the month stands. More values may be added in /v1: treat one you do not know as `preliminary`.
     * @param value Value to set for the state property.
     */
    public void setState(@jakarta.annotation.Nullable final String value) {
        this.state = value;
    }
    /**
     * Sets the tagged property value. Whether any of its cost carries a value of the key. False when its bill has no tags: then all of its cost is untagged.
     * @param value Value to set for the tagged property.
     */
    public void setTagged(@jakarta.annotation.Nullable final Boolean value) {
        this.tagged = value;
    }
    /**
     * Sets the untagged property value. Its untagged cost no shared cost took. A decimal string, never rounded. Null for a partial key.
     * @param value Value to set for the untagged property.
     */
    public void setUntagged(@jakarta.annotation.Nullable final String value) {
        this.untagged = value;
    }
}
