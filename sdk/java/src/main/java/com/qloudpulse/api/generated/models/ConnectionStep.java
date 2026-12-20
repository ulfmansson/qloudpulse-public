package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.AdditionalDataHolder;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.time.OffsetDateTime;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
@jakarta.annotation.Generated("com.microsoft.kiota")
public class ConnectionStep implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * When it happened. Null while it has not, or where nothing records when.
     */
    private OffsetDateTime at;
    /**
     * The done property
     */
    private Boolean done;
    /**
     * For the connection: `connected`, `credential_checked` (not for a cluster) and `first_figure` (AWS and clusters). For a collect source: `connected`, `role_works`, `bundle_sent`, `bundle_received`, `bundle_read`, `figures_ready`.
     */
    private String name;
    /**
     * Instantiates a new {@link ConnectionStep} and sets the default values.
     */
    public ConnectionStep() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link ConnectionStep}
     */
    @jakarta.annotation.Nonnull
    public static ConnectionStep createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new ConnectionStep();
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
     * Gets the at property value. When it happened. Null while it has not, or where nothing records when.
     * @return a {@link OffsetDateTime}
     */
    @jakarta.annotation.Nullable
    public OffsetDateTime getAt() {
        return this.at;
    }
    /**
     * Gets the done property value. The done property
     * @return a {@link Boolean}
     */
    @jakarta.annotation.Nullable
    public Boolean getDone() {
        return this.done;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(3);
        deserializerMap.put("at", (n) -> { this.setAt(n.getOffsetDateTimeValue()); });
        deserializerMap.put("done", (n) -> { this.setDone(n.getBooleanValue()); });
        deserializerMap.put("name", (n) -> { this.setName(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the name property value. For the connection: `connected`, `credential_checked` (not for a cluster) and `first_figure` (AWS and clusters). For a collect source: `connected`, `role_works`, `bundle_sent`, `bundle_received`, `bundle_read`, `figures_ready`.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getName() {
        return this.name;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeOffsetDateTimeValue("at", this.getAt());
        writer.writeBooleanValue("done", this.getDone());
        writer.writeStringValue("name", this.getName());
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
     * Sets the at property value. When it happened. Null while it has not, or where nothing records when.
     * @param value Value to set for the at property.
     */
    public void setAt(@jakarta.annotation.Nullable final OffsetDateTime value) {
        this.at = value;
    }
    /**
     * Sets the done property value. The done property
     * @param value Value to set for the done property.
     */
    public void setDone(@jakarta.annotation.Nullable final Boolean value) {
        this.done = value;
    }
    /**
     * Sets the name property value. For the connection: `connected`, `credential_checked` (not for a cluster) and `first_figure` (AWS and clusters). For a collect source: `connected`, `role_works`, `bundle_sent`, `bundle_received`, `bundle_read`, `figures_ready`.
     * @param value Value to set for the name property.
     */
    public void setName(@jakarta.annotation.Nullable final String value) {
        this.name = value;
    }
}
