package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.AdditionalDataHolder;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.time.OffsetDateTime;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
import java.util.UUID;
/**
 * An export and where it stands: `queued`, then `building`, then `ready` or `failed`. Kept 7 days from when it was asked for.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class Export implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * When it and its file are deleted, 7 days after it was asked for.
     */
    private OffsetDateTime expiresAt;
    /**
     * Where to download it, with the same key, once it is ready; a path on this host.
     */
    private String file;
    /**
     * The file&apos;s name, once it is ready.
     */
    private String fileName;
    /**
     * When its build ended, ready or failed.
     */
    private OffsetDateTime finishedAt;
    /**
     * The first month, such as 2026-01.
     */
    private String from;
    /**
     * Its id, for `GET /v1/exports/{id}`.
     */
    private UUID id;
    /**
     * `focus`: the bill as FOCUS 1.0. `everything`: one zip of all of it. More values may be added in /v1: treat one you do not know as a kind of file you do not read.
     */
    private String kind;
    /**
     * Why it failed.
     */
    private String reason;
    /**
     * When it was asked for.
     */
    private OffsetDateTime requestedAt;
    /**
     * The file&apos;s size in bytes, compressed, once it is ready.
     */
    private Long sizeBytes;
    /**
     * When its build started.
     */
    private OffsetDateTime startedAt;
    /**
     * Where it stands. Poll `GET /v1/exports/{id}` until it is `ready` or `failed`. More values may be added in /v1: treat one you do not know as not ready yet, and keep polling until `finishedAt` is set.
     */
    private String state;
    /**
     * The last month, whole.
     */
    private String to;
    /**
     * Instantiates a new {@link Export} and sets the default values.
     */
    public Export() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link Export}
     */
    @jakarta.annotation.Nonnull
    public static Export createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new Export();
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
     * Gets the expiresAt property value. When it and its file are deleted, 7 days after it was asked for.
     * @return a {@link OffsetDateTime}
     */
    @jakarta.annotation.Nullable
    public OffsetDateTime getExpiresAt() {
        return this.expiresAt;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(13);
        deserializerMap.put("expiresAt", (n) -> { this.setExpiresAt(n.getOffsetDateTimeValue()); });
        deserializerMap.put("file", (n) -> { this.setFile(n.getStringValue()); });
        deserializerMap.put("fileName", (n) -> { this.setFileName(n.getStringValue()); });
        deserializerMap.put("finishedAt", (n) -> { this.setFinishedAt(n.getOffsetDateTimeValue()); });
        deserializerMap.put("from", (n) -> { this.setFrom(n.getStringValue()); });
        deserializerMap.put("id", (n) -> { this.setId(n.getUUIDValue()); });
        deserializerMap.put("kind", (n) -> { this.setKind(n.getStringValue()); });
        deserializerMap.put("reason", (n) -> { this.setReason(n.getStringValue()); });
        deserializerMap.put("requestedAt", (n) -> { this.setRequestedAt(n.getOffsetDateTimeValue()); });
        deserializerMap.put("sizeBytes", (n) -> { this.setSizeBytes(n.getLongValue()); });
        deserializerMap.put("startedAt", (n) -> { this.setStartedAt(n.getOffsetDateTimeValue()); });
        deserializerMap.put("state", (n) -> { this.setState(n.getStringValue()); });
        deserializerMap.put("to", (n) -> { this.setTo(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the file property value. Where to download it, with the same key, once it is ready; a path on this host.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getFile() {
        return this.file;
    }
    /**
     * Gets the fileName property value. The file&apos;s name, once it is ready.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getFileName() {
        return this.fileName;
    }
    /**
     * Gets the finishedAt property value. When its build ended, ready or failed.
     * @return a {@link OffsetDateTime}
     */
    @jakarta.annotation.Nullable
    public OffsetDateTime getFinishedAt() {
        return this.finishedAt;
    }
    /**
     * Gets the from property value. The first month, such as 2026-01.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getFrom() {
        return this.from;
    }
    /**
     * Gets the id property value. Its id, for `GET /v1/exports/{id}`.
     * @return a {@link UUID}
     */
    @jakarta.annotation.Nullable
    public UUID getId() {
        return this.id;
    }
    /**
     * Gets the kind property value. `focus`: the bill as FOCUS 1.0. `everything`: one zip of all of it. More values may be added in /v1: treat one you do not know as a kind of file you do not read.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getKind() {
        return this.kind;
    }
    /**
     * Gets the reason property value. Why it failed.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getReason() {
        return this.reason;
    }
    /**
     * Gets the requestedAt property value. When it was asked for.
     * @return a {@link OffsetDateTime}
     */
    @jakarta.annotation.Nullable
    public OffsetDateTime getRequestedAt() {
        return this.requestedAt;
    }
    /**
     * Gets the sizeBytes property value. The file&apos;s size in bytes, compressed, once it is ready.
     * @return a {@link Long}
     */
    @jakarta.annotation.Nullable
    public Long getSizeBytes() {
        return this.sizeBytes;
    }
    /**
     * Gets the startedAt property value. When its build started.
     * @return a {@link OffsetDateTime}
     */
    @jakarta.annotation.Nullable
    public OffsetDateTime getStartedAt() {
        return this.startedAt;
    }
    /**
     * Gets the state property value. Where it stands. Poll `GET /v1/exports/{id}` until it is `ready` or `failed`. More values may be added in /v1: treat one you do not know as not ready yet, and keep polling until `finishedAt` is set.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getState() {
        return this.state;
    }
    /**
     * Gets the to property value. The last month, whole.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getTo() {
        return this.to;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeOffsetDateTimeValue("expiresAt", this.getExpiresAt());
        writer.writeStringValue("file", this.getFile());
        writer.writeStringValue("fileName", this.getFileName());
        writer.writeOffsetDateTimeValue("finishedAt", this.getFinishedAt());
        writer.writeStringValue("from", this.getFrom());
        writer.writeUUIDValue("id", this.getId());
        writer.writeStringValue("kind", this.getKind());
        writer.writeStringValue("reason", this.getReason());
        writer.writeOffsetDateTimeValue("requestedAt", this.getRequestedAt());
        writer.writeLongValue("sizeBytes", this.getSizeBytes());
        writer.writeOffsetDateTimeValue("startedAt", this.getStartedAt());
        writer.writeStringValue("state", this.getState());
        writer.writeStringValue("to", this.getTo());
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
     * Sets the expiresAt property value. When it and its file are deleted, 7 days after it was asked for.
     * @param value Value to set for the expiresAt property.
     */
    public void setExpiresAt(@jakarta.annotation.Nullable final OffsetDateTime value) {
        this.expiresAt = value;
    }
    /**
     * Sets the file property value. Where to download it, with the same key, once it is ready; a path on this host.
     * @param value Value to set for the file property.
     */
    public void setFile(@jakarta.annotation.Nullable final String value) {
        this.file = value;
    }
    /**
     * Sets the fileName property value. The file&apos;s name, once it is ready.
     * @param value Value to set for the fileName property.
     */
    public void setFileName(@jakarta.annotation.Nullable final String value) {
        this.fileName = value;
    }
    /**
     * Sets the finishedAt property value. When its build ended, ready or failed.
     * @param value Value to set for the finishedAt property.
     */
    public void setFinishedAt(@jakarta.annotation.Nullable final OffsetDateTime value) {
        this.finishedAt = value;
    }
    /**
     * Sets the from property value. The first month, such as 2026-01.
     * @param value Value to set for the from property.
     */
    public void setFrom(@jakarta.annotation.Nullable final String value) {
        this.from = value;
    }
    /**
     * Sets the id property value. Its id, for `GET /v1/exports/{id}`.
     * @param value Value to set for the id property.
     */
    public void setId(@jakarta.annotation.Nullable final UUID value) {
        this.id = value;
    }
    /**
     * Sets the kind property value. `focus`: the bill as FOCUS 1.0. `everything`: one zip of all of it. More values may be added in /v1: treat one you do not know as a kind of file you do not read.
     * @param value Value to set for the kind property.
     */
    public void setKind(@jakarta.annotation.Nullable final String value) {
        this.kind = value;
    }
    /**
     * Sets the reason property value. Why it failed.
     * @param value Value to set for the reason property.
     */
    public void setReason(@jakarta.annotation.Nullable final String value) {
        this.reason = value;
    }
    /**
     * Sets the requestedAt property value. When it was asked for.
     * @param value Value to set for the requestedAt property.
     */
    public void setRequestedAt(@jakarta.annotation.Nullable final OffsetDateTime value) {
        this.requestedAt = value;
    }
    /**
     * Sets the sizeBytes property value. The file&apos;s size in bytes, compressed, once it is ready.
     * @param value Value to set for the sizeBytes property.
     */
    public void setSizeBytes(@jakarta.annotation.Nullable final Long value) {
        this.sizeBytes = value;
    }
    /**
     * Sets the startedAt property value. When its build started.
     * @param value Value to set for the startedAt property.
     */
    public void setStartedAt(@jakarta.annotation.Nullable final OffsetDateTime value) {
        this.startedAt = value;
    }
    /**
     * Sets the state property value. Where it stands. Poll `GET /v1/exports/{id}` until it is `ready` or `failed`. More values may be added in /v1: treat one you do not know as not ready yet, and keep polling until `finishedAt` is set.
     * @param value Value to set for the state property.
     */
    public void setState(@jakarta.annotation.Nullable final String value) {
        this.state = value;
    }
    /**
     * Sets the to property value. The last month, whole.
     * @param value Value to set for the to property.
     */
    public void setTo(@jakarta.annotation.Nullable final String value) {
        this.to = value;
    }
}
