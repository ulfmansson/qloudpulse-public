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
public class Connection implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * When its credential last passed a check, where there is one.
     */
    private OffsetDateTime checkedAt;
    /**
     * The start of the newest hour of its data (AWS), or when its agent last sent (a cluster). Null when none yet, or not known for its kind.
     */
    private OffsetDateTime latest;
    /**
     * The name your company gave it.
     */
    private String name;
    /**
     * Why it is failing, in a word: `refused` (the role refuses us), `paused`, `stopped` (its data stopped), `silent` (a cluster that never sent), or the connection check&apos;s own word. Null unless failing.
     */
    private String problem;
    /**
     * The provider&apos;s key: `aws`, `kubernetes`, `azure`, `google`, `digitalocean`, `datadog`, `anthropic` and the rest, as the connection&apos;s own page names it.
     */
    private String provider;
    /**
     * What the connection&apos;s own page knows it by: an AWS account id, a cluster&apos;s name, a connection&apos;s id. Its address is `/v1/connections/{provider}/{ref}`.
     */
    private String ref;
    /**
     * When it was connected, where that is kept.
     */
    private OffsetDateTime since;
    /**
     * `receiving`: its data is arriving. `waiting`: connected, its first data not in yet. `failing`: see `problem`. `checked`: a connection read with a key, whose key passed its latest check; nothing records when its data last arrived. `unknown`: what would tell could not be read just now. A word a later version adds reads as `unknown`.
     */
    private ConnectionStatus status;
    /**
     * Instantiates a new {@link Connection} and sets the default values.
     */
    public Connection() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link Connection}
     */
    @jakarta.annotation.Nonnull
    public static Connection createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new Connection();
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
     * Gets the checkedAt property value. When its credential last passed a check, where there is one.
     * @return a {@link OffsetDateTime}
     */
    @jakarta.annotation.Nullable
    public OffsetDateTime getCheckedAt() {
        return this.checkedAt;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(8);
        deserializerMap.put("checkedAt", (n) -> { this.setCheckedAt(n.getOffsetDateTimeValue()); });
        deserializerMap.put("latest", (n) -> { this.setLatest(n.getOffsetDateTimeValue()); });
        deserializerMap.put("name", (n) -> { this.setName(n.getStringValue()); });
        deserializerMap.put("problem", (n) -> { this.setProblem(n.getStringValue()); });
        deserializerMap.put("provider", (n) -> { this.setProvider(n.getStringValue()); });
        deserializerMap.put("ref", (n) -> { this.setRef(n.getStringValue()); });
        deserializerMap.put("since", (n) -> { this.setSince(n.getOffsetDateTimeValue()); });
        deserializerMap.put("status", (n) -> { this.setStatus(n.getEnumValue(ConnectionStatus::forValue)); });
        return deserializerMap;
    }
    /**
     * Gets the latest property value. The start of the newest hour of its data (AWS), or when its agent last sent (a cluster). Null when none yet, or not known for its kind.
     * @return a {@link OffsetDateTime}
     */
    @jakarta.annotation.Nullable
    public OffsetDateTime getLatest() {
        return this.latest;
    }
    /**
     * Gets the name property value. The name your company gave it.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getName() {
        return this.name;
    }
    /**
     * Gets the problem property value. Why it is failing, in a word: `refused` (the role refuses us), `paused`, `stopped` (its data stopped), `silent` (a cluster that never sent), or the connection check&apos;s own word. Null unless failing.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getProblem() {
        return this.problem;
    }
    /**
     * Gets the provider property value. The provider&apos;s key: `aws`, `kubernetes`, `azure`, `google`, `digitalocean`, `datadog`, `anthropic` and the rest, as the connection&apos;s own page names it.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getProvider() {
        return this.provider;
    }
    /**
     * Gets the ref property value. What the connection&apos;s own page knows it by: an AWS account id, a cluster&apos;s name, a connection&apos;s id. Its address is `/v1/connections/{provider}/{ref}`.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getRef() {
        return this.ref;
    }
    /**
     * Gets the since property value. When it was connected, where that is kept.
     * @return a {@link OffsetDateTime}
     */
    @jakarta.annotation.Nullable
    public OffsetDateTime getSince() {
        return this.since;
    }
    /**
     * Gets the status property value. `receiving`: its data is arriving. `waiting`: connected, its first data not in yet. `failing`: see `problem`. `checked`: a connection read with a key, whose key passed its latest check; nothing records when its data last arrived. `unknown`: what would tell could not be read just now. A word a later version adds reads as `unknown`.
     * @return a {@link ConnectionStatus}
     */
    @jakarta.annotation.Nullable
    public ConnectionStatus getStatus() {
        return this.status;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeOffsetDateTimeValue("checkedAt", this.getCheckedAt());
        writer.writeOffsetDateTimeValue("latest", this.getLatest());
        writer.writeStringValue("name", this.getName());
        writer.writeStringValue("problem", this.getProblem());
        writer.writeStringValue("provider", this.getProvider());
        writer.writeStringValue("ref", this.getRef());
        writer.writeOffsetDateTimeValue("since", this.getSince());
        writer.writeEnumValue("status", this.getStatus());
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
     * Sets the checkedAt property value. When its credential last passed a check, where there is one.
     * @param value Value to set for the checkedAt property.
     */
    public void setCheckedAt(@jakarta.annotation.Nullable final OffsetDateTime value) {
        this.checkedAt = value;
    }
    /**
     * Sets the latest property value. The start of the newest hour of its data (AWS), or when its agent last sent (a cluster). Null when none yet, or not known for its kind.
     * @param value Value to set for the latest property.
     */
    public void setLatest(@jakarta.annotation.Nullable final OffsetDateTime value) {
        this.latest = value;
    }
    /**
     * Sets the name property value. The name your company gave it.
     * @param value Value to set for the name property.
     */
    public void setName(@jakarta.annotation.Nullable final String value) {
        this.name = value;
    }
    /**
     * Sets the problem property value. Why it is failing, in a word: `refused` (the role refuses us), `paused`, `stopped` (its data stopped), `silent` (a cluster that never sent), or the connection check&apos;s own word. Null unless failing.
     * @param value Value to set for the problem property.
     */
    public void setProblem(@jakarta.annotation.Nullable final String value) {
        this.problem = value;
    }
    /**
     * Sets the provider property value. The provider&apos;s key: `aws`, `kubernetes`, `azure`, `google`, `digitalocean`, `datadog`, `anthropic` and the rest, as the connection&apos;s own page names it.
     * @param value Value to set for the provider property.
     */
    public void setProvider(@jakarta.annotation.Nullable final String value) {
        this.provider = value;
    }
    /**
     * Sets the ref property value. What the connection&apos;s own page knows it by: an AWS account id, a cluster&apos;s name, a connection&apos;s id. Its address is `/v1/connections/{provider}/{ref}`.
     * @param value Value to set for the ref property.
     */
    public void setRef(@jakarta.annotation.Nullable final String value) {
        this.ref = value;
    }
    /**
     * Sets the since property value. When it was connected, where that is kept.
     * @param value Value to set for the since property.
     */
    public void setSince(@jakarta.annotation.Nullable final OffsetDateTime value) {
        this.since = value;
    }
    /**
     * Sets the status property value. `receiving`: its data is arriving. `waiting`: connected, its first data not in yet. `failing`: see `problem`. `checked`: a connection read with a key, whose key passed its latest check; nothing records when its data last arrived. `unknown`: what would tell could not be read just now. A word a later version adds reads as `unknown`.
     * @param value Value to set for the status property.
     */
    public void setStatus(@jakarta.annotation.Nullable final ConnectionStatus value) {
        this.status = value;
    }
}
