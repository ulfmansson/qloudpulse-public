package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.AdditionalDataHolder;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.time.OffsetDateTime;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * One change, marked on the cost charts. Only `title` is required. Fields the endpoint does not read are dropped.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class Event implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * When it happened, with its offset, from 30 days back to an hour ahead. Without it, when it arrived.
     */
    private OffsetDateTime at;
    /**
     * Where; matched to the source&apos;s environment tag.
     */
    private String environment;
    /**
     * What an infrastructure-as-code change touched, up to 1,000 resources, so the change can be followed to the cost it caused (docs/adr/0124). `qloudpulse-stack` writes it; the Events page shows its fields.
     */
    private EventIac iac;
    /**
     * Your own key for the event: one sent again with the same id replaces it, so a retry adds nothing twice.
     */
    private String id;
    /**
     * What changed; matched to the source&apos;s service tag.
     */
    private String service;
    /**
     * Your own; a tag with a cost tag&apos;s name is matched too.
     */
    private EventTags tags;
    /**
     * What the marker says. Up to 200 characters.
     */
    private String title;
    /**
     * What kind of change. Without it, the source&apos;s kind. This list is what the route takes; it may take more in /v1, so a client that reads events back must expect types it does not know.
     */
    private EventType type;
    /**
     * The marker links to it. https only.
     */
    private String url;
    /**
     * The release, tag or commit.
     */
    private String version;
    /**
     * Instantiates a new {@link Event} and sets the default values.
     */
    public Event() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link Event}
     */
    @jakarta.annotation.Nonnull
    public static Event createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new Event();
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
     * Gets the at property value. When it happened, with its offset, from 30 days back to an hour ahead. Without it, when it arrived.
     * @return a {@link OffsetDateTime}
     */
    @jakarta.annotation.Nullable
    public OffsetDateTime getAt() {
        return this.at;
    }
    /**
     * Gets the environment property value. Where; matched to the source&apos;s environment tag.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getEnvironment() {
        return this.environment;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(10);
        deserializerMap.put("at", (n) -> { this.setAt(n.getOffsetDateTimeValue()); });
        deserializerMap.put("environment", (n) -> { this.setEnvironment(n.getStringValue()); });
        deserializerMap.put("iac", (n) -> { this.setIac(n.getObjectValue(EventIac::createFromDiscriminatorValue)); });
        deserializerMap.put("id", (n) -> { this.setId(n.getStringValue()); });
        deserializerMap.put("service", (n) -> { this.setService(n.getStringValue()); });
        deserializerMap.put("tags", (n) -> { this.setTags(n.getObjectValue(EventTags::createFromDiscriminatorValue)); });
        deserializerMap.put("title", (n) -> { this.setTitle(n.getStringValue()); });
        deserializerMap.put("type", (n) -> { this.setType(n.getEnumValue(EventType::forValue)); });
        deserializerMap.put("url", (n) -> { this.setUrl(n.getStringValue()); });
        deserializerMap.put("version", (n) -> { this.setVersion(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the iac property value. What an infrastructure-as-code change touched, up to 1,000 resources, so the change can be followed to the cost it caused (docs/adr/0124). `qloudpulse-stack` writes it; the Events page shows its fields.
     * @return a {@link EventIac}
     */
    @jakarta.annotation.Nullable
    public EventIac getIac() {
        return this.iac;
    }
    /**
     * Gets the id property value. Your own key for the event: one sent again with the same id replaces it, so a retry adds nothing twice.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getId() {
        return this.id;
    }
    /**
     * Gets the service property value. What changed; matched to the source&apos;s service tag.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getService() {
        return this.service;
    }
    /**
     * Gets the tags property value. Your own; a tag with a cost tag&apos;s name is matched too.
     * @return a {@link EventTags}
     */
    @jakarta.annotation.Nullable
    public EventTags getTags() {
        return this.tags;
    }
    /**
     * Gets the title property value. What the marker says. Up to 200 characters.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getTitle() {
        return this.title;
    }
    /**
     * Gets the type property value. What kind of change. Without it, the source&apos;s kind. This list is what the route takes; it may take more in /v1, so a client that reads events back must expect types it does not know.
     * @return a {@link EventType}
     */
    @jakarta.annotation.Nullable
    public EventType getType() {
        return this.type;
    }
    /**
     * Gets the url property value. The marker links to it. https only.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getUrl() {
        return this.url;
    }
    /**
     * Gets the version property value. The release, tag or commit.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getVersion() {
        return this.version;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeOffsetDateTimeValue("at", this.getAt());
        writer.writeStringValue("environment", this.getEnvironment());
        writer.writeObjectValue("iac", this.getIac());
        writer.writeStringValue("id", this.getId());
        writer.writeStringValue("service", this.getService());
        writer.writeObjectValue("tags", this.getTags());
        writer.writeStringValue("title", this.getTitle());
        writer.writeEnumValue("type", this.getType());
        writer.writeStringValue("url", this.getUrl());
        writer.writeStringValue("version", this.getVersion());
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
     * Sets the at property value. When it happened, with its offset, from 30 days back to an hour ahead. Without it, when it arrived.
     * @param value Value to set for the at property.
     */
    public void setAt(@jakarta.annotation.Nullable final OffsetDateTime value) {
        this.at = value;
    }
    /**
     * Sets the environment property value. Where; matched to the source&apos;s environment tag.
     * @param value Value to set for the environment property.
     */
    public void setEnvironment(@jakarta.annotation.Nullable final String value) {
        this.environment = value;
    }
    /**
     * Sets the iac property value. What an infrastructure-as-code change touched, up to 1,000 resources, so the change can be followed to the cost it caused (docs/adr/0124). `qloudpulse-stack` writes it; the Events page shows its fields.
     * @param value Value to set for the iac property.
     */
    public void setIac(@jakarta.annotation.Nullable final EventIac value) {
        this.iac = value;
    }
    /**
     * Sets the id property value. Your own key for the event: one sent again with the same id replaces it, so a retry adds nothing twice.
     * @param value Value to set for the id property.
     */
    public void setId(@jakarta.annotation.Nullable final String value) {
        this.id = value;
    }
    /**
     * Sets the service property value. What changed; matched to the source&apos;s service tag.
     * @param value Value to set for the service property.
     */
    public void setService(@jakarta.annotation.Nullable final String value) {
        this.service = value;
    }
    /**
     * Sets the tags property value. Your own; a tag with a cost tag&apos;s name is matched too.
     * @param value Value to set for the tags property.
     */
    public void setTags(@jakarta.annotation.Nullable final EventTags value) {
        this.tags = value;
    }
    /**
     * Sets the title property value. What the marker says. Up to 200 characters.
     * @param value Value to set for the title property.
     */
    public void setTitle(@jakarta.annotation.Nullable final String value) {
        this.title = value;
    }
    /**
     * Sets the type property value. What kind of change. Without it, the source&apos;s kind. This list is what the route takes; it may take more in /v1, so a client that reads events back must expect types it does not know.
     * @param value Value to set for the type property.
     */
    public void setType(@jakarta.annotation.Nullable final EventType value) {
        this.type = value;
    }
    /**
     * Sets the url property value. The marker links to it. https only.
     * @param value Value to set for the url property.
     */
    public void setUrl(@jakarta.annotation.Nullable final String value) {
        this.url = value;
    }
    /**
     * Sets the version property value. The release, tag or commit.
     * @param value Value to set for the version property.
     */
    public void setVersion(@jakarta.annotation.Nullable final String value) {
        this.version = value;
    }
}
