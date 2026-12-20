package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.AdditionalDataHolder;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * The setup of the `qloudpulse-collect` source that feeds the account, where one does.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class ConnectionDetailCollect implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * Its figures are ready.
     */
    private Boolean done;
    /**
     * Whether its client reported any step. False where it reports none, so its first three steps stay blank whatever happened.
     */
    private Boolean reported;
    /**
     * The source&apos;s `source_id`.
     */
    private String sourceId;
    /**
     * The steps property
     */
    private java.util.List<ConnectionStep> steps;
    /**
     * Instantiates a new {@link ConnectionDetailCollect} and sets the default values.
     */
    public ConnectionDetailCollect() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link ConnectionDetailCollect}
     */
    @jakarta.annotation.Nonnull
    public static ConnectionDetailCollect createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new ConnectionDetailCollect();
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
     * Gets the done property value. Its figures are ready.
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
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(4);
        deserializerMap.put("done", (n) -> { this.setDone(n.getBooleanValue()); });
        deserializerMap.put("reported", (n) -> { this.setReported(n.getBooleanValue()); });
        deserializerMap.put("sourceId", (n) -> { this.setSourceId(n.getStringValue()); });
        deserializerMap.put("steps", (n) -> { this.setSteps(n.getCollectionOfObjectValues(ConnectionStep::createFromDiscriminatorValue)); });
        return deserializerMap;
    }
    /**
     * Gets the reported property value. Whether its client reported any step. False where it reports none, so its first three steps stay blank whatever happened.
     * @return a {@link Boolean}
     */
    @jakarta.annotation.Nullable
    public Boolean getReported() {
        return this.reported;
    }
    /**
     * Gets the sourceId property value. The source&apos;s `source_id`.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getSourceId() {
        return this.sourceId;
    }
    /**
     * Gets the steps property value. The steps property
     * @return a {@link java.util.List<ConnectionStep>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<ConnectionStep> getSteps() {
        return this.steps;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeBooleanValue("done", this.getDone());
        writer.writeBooleanValue("reported", this.getReported());
        writer.writeStringValue("sourceId", this.getSourceId());
        writer.writeCollectionOfObjectValues("steps", this.getSteps());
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
     * Sets the done property value. Its figures are ready.
     * @param value Value to set for the done property.
     */
    public void setDone(@jakarta.annotation.Nullable final Boolean value) {
        this.done = value;
    }
    /**
     * Sets the reported property value. Whether its client reported any step. False where it reports none, so its first three steps stay blank whatever happened.
     * @param value Value to set for the reported property.
     */
    public void setReported(@jakarta.annotation.Nullable final Boolean value) {
        this.reported = value;
    }
    /**
     * Sets the sourceId property value. The source&apos;s `source_id`.
     * @param value Value to set for the sourceId property.
     */
    public void setSourceId(@jakarta.annotation.Nullable final String value) {
        this.sourceId = value;
    }
    /**
     * Sets the steps property value. The steps property
     * @param value Value to set for the steps property.
     */
    public void setSteps(@jakarta.annotation.Nullable final java.util.List<ConnectionStep> value) {
        this.steps = value;
    }
}
