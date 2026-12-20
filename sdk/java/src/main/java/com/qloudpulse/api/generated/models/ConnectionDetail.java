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
public class ConnectionDetail implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * When this was worked out.
     */
    private OffsetDateTime at;
    /**
     * The setup of the `qloudpulse-collect` source that feeds the account, where one does.
     */
    private ConnectionDetailCollect collect;
    /**
     * Whether a client can stop polling: it is `receiving`, it is `checked`, or its collect source&apos;s figures are ready.
     */
    private Boolean done;
    /**
     * As in `/v1/connections`: the start of the newest hour of its data (AWS), or when it last sent (a cluster); null before its first figure.
     */
    private OffsetDateTime latest;
    /**
     * The name your company gave it, or the account where it has none.
     */
    private String name;
    /**
     * As in `/v1/connections`.
     */
    private String problem;
    /**
     * As asked.
     */
    private String provider;
    /**
     * As asked.
     */
    private String ref;
    /**
     * `receiving`: its data is arriving. `waiting`: connected, its first data not in yet. `failing`: see `problem`. `checked`: a connection read with a key, whose key passed its latest check; nothing records when its data last arrived. `unknown`: what would tell could not be read just now. A word a later version adds reads as `unknown`.
     */
    private ConnectionDetailStatus status;
    /**
     * The connection&apos;s own steps, in order. Empty for an account only a collect source feeds.
     */
    private java.util.List<ConnectionStep> steps;
    /**
     * Instantiates a new {@link ConnectionDetail} and sets the default values.
     */
    public ConnectionDetail() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link ConnectionDetail}
     */
    @jakarta.annotation.Nonnull
    public static ConnectionDetail createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new ConnectionDetail();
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
     * Gets the at property value. When this was worked out.
     * @return a {@link OffsetDateTime}
     */
    @jakarta.annotation.Nullable
    public OffsetDateTime getAt() {
        return this.at;
    }
    /**
     * Gets the collect property value. The setup of the `qloudpulse-collect` source that feeds the account, where one does.
     * @return a {@link ConnectionDetailCollect}
     */
    @jakarta.annotation.Nullable
    public ConnectionDetailCollect getCollect() {
        return this.collect;
    }
    /**
     * Gets the done property value. Whether a client can stop polling: it is `receiving`, it is `checked`, or its collect source&apos;s figures are ready.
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
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(10);
        deserializerMap.put("at", (n) -> { this.setAt(n.getOffsetDateTimeValue()); });
        deserializerMap.put("collect", (n) -> { this.setCollect(n.getObjectValue(ConnectionDetailCollect::createFromDiscriminatorValue)); });
        deserializerMap.put("done", (n) -> { this.setDone(n.getBooleanValue()); });
        deserializerMap.put("latest", (n) -> { this.setLatest(n.getOffsetDateTimeValue()); });
        deserializerMap.put("name", (n) -> { this.setName(n.getStringValue()); });
        deserializerMap.put("problem", (n) -> { this.setProblem(n.getStringValue()); });
        deserializerMap.put("provider", (n) -> { this.setProvider(n.getStringValue()); });
        deserializerMap.put("ref", (n) -> { this.setRef(n.getStringValue()); });
        deserializerMap.put("status", (n) -> { this.setStatus(n.getEnumValue(ConnectionDetailStatus::forValue)); });
        deserializerMap.put("steps", (n) -> { this.setSteps(n.getCollectionOfObjectValues(ConnectionStep::createFromDiscriminatorValue)); });
        return deserializerMap;
    }
    /**
     * Gets the latest property value. As in `/v1/connections`: the start of the newest hour of its data (AWS), or when it last sent (a cluster); null before its first figure.
     * @return a {@link OffsetDateTime}
     */
    @jakarta.annotation.Nullable
    public OffsetDateTime getLatest() {
        return this.latest;
    }
    /**
     * Gets the name property value. The name your company gave it, or the account where it has none.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getName() {
        return this.name;
    }
    /**
     * Gets the problem property value. As in `/v1/connections`.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getProblem() {
        return this.problem;
    }
    /**
     * Gets the provider property value. As asked.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getProvider() {
        return this.provider;
    }
    /**
     * Gets the ref property value. As asked.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getRef() {
        return this.ref;
    }
    /**
     * Gets the status property value. `receiving`: its data is arriving. `waiting`: connected, its first data not in yet. `failing`: see `problem`. `checked`: a connection read with a key, whose key passed its latest check; nothing records when its data last arrived. `unknown`: what would tell could not be read just now. A word a later version adds reads as `unknown`.
     * @return a {@link ConnectionDetailStatus}
     */
    @jakarta.annotation.Nullable
    public ConnectionDetailStatus getStatus() {
        return this.status;
    }
    /**
     * Gets the steps property value. The connection&apos;s own steps, in order. Empty for an account only a collect source feeds.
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
        writer.writeOffsetDateTimeValue("at", this.getAt());
        writer.writeObjectValue("collect", this.getCollect());
        writer.writeBooleanValue("done", this.getDone());
        writer.writeOffsetDateTimeValue("latest", this.getLatest());
        writer.writeStringValue("name", this.getName());
        writer.writeStringValue("problem", this.getProblem());
        writer.writeStringValue("provider", this.getProvider());
        writer.writeStringValue("ref", this.getRef());
        writer.writeEnumValue("status", this.getStatus());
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
     * Sets the at property value. When this was worked out.
     * @param value Value to set for the at property.
     */
    public void setAt(@jakarta.annotation.Nullable final OffsetDateTime value) {
        this.at = value;
    }
    /**
     * Sets the collect property value. The setup of the `qloudpulse-collect` source that feeds the account, where one does.
     * @param value Value to set for the collect property.
     */
    public void setCollect(@jakarta.annotation.Nullable final ConnectionDetailCollect value) {
        this.collect = value;
    }
    /**
     * Sets the done property value. Whether a client can stop polling: it is `receiving`, it is `checked`, or its collect source&apos;s figures are ready.
     * @param value Value to set for the done property.
     */
    public void setDone(@jakarta.annotation.Nullable final Boolean value) {
        this.done = value;
    }
    /**
     * Sets the latest property value. As in `/v1/connections`: the start of the newest hour of its data (AWS), or when it last sent (a cluster); null before its first figure.
     * @param value Value to set for the latest property.
     */
    public void setLatest(@jakarta.annotation.Nullable final OffsetDateTime value) {
        this.latest = value;
    }
    /**
     * Sets the name property value. The name your company gave it, or the account where it has none.
     * @param value Value to set for the name property.
     */
    public void setName(@jakarta.annotation.Nullable final String value) {
        this.name = value;
    }
    /**
     * Sets the problem property value. As in `/v1/connections`.
     * @param value Value to set for the problem property.
     */
    public void setProblem(@jakarta.annotation.Nullable final String value) {
        this.problem = value;
    }
    /**
     * Sets the provider property value. As asked.
     * @param value Value to set for the provider property.
     */
    public void setProvider(@jakarta.annotation.Nullable final String value) {
        this.provider = value;
    }
    /**
     * Sets the ref property value. As asked.
     * @param value Value to set for the ref property.
     */
    public void setRef(@jakarta.annotation.Nullable final String value) {
        this.ref = value;
    }
    /**
     * Sets the status property value. `receiving`: its data is arriving. `waiting`: connected, its first data not in yet. `failing`: see `problem`. `checked`: a connection read with a key, whose key passed its latest check; nothing records when its data last arrived. `unknown`: what would tell could not be read just now. A word a later version adds reads as `unknown`.
     * @param value Value to set for the status property.
     */
    public void setStatus(@jakarta.annotation.Nullable final ConnectionDetailStatus value) {
        this.status = value;
    }
    /**
     * Sets the steps property value. The connection&apos;s own steps, in order. Empty for an account only a collect source feeds.
     * @param value Value to set for the steps property.
     */
    public void setSteps(@jakarta.annotation.Nullable final java.util.List<ConnectionStep> value) {
        this.steps = value;
    }
}
