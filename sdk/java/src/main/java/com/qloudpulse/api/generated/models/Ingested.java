package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.AdditionalDataHolder;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * What `POST /v1/events` answers: how many events were taken, and for a 400 each refused event&apos;s place in `events` (0 for a single event) and why. A batch is taken whole or not at all.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class Ingested implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * On a 400, one entry per refused event.
     */
    private java.util.List<IngestedProblems> problems;
    /**
     * How many events were taken: 0 on a 400.
     */
    private Integer taken;
    /**
     * `Taken`, or `Refused: nothing was taken`.
     */
    private String title;
    /**
     * Instantiates a new {@link Ingested} and sets the default values.
     */
    public Ingested() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link Ingested}
     */
    @jakarta.annotation.Nonnull
    public static Ingested createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new Ingested();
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
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(3);
        deserializerMap.put("problems", (n) -> { this.setProblems(n.getCollectionOfObjectValues(IngestedProblems::createFromDiscriminatorValue)); });
        deserializerMap.put("taken", (n) -> { this.setTaken(n.getIntegerValue()); });
        deserializerMap.put("title", (n) -> { this.setTitle(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the problems property value. On a 400, one entry per refused event.
     * @return a {@link java.util.List<IngestedProblems>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<IngestedProblems> getProblems() {
        return this.problems;
    }
    /**
     * Gets the taken property value. How many events were taken: 0 on a 400.
     * @return a {@link Integer}
     */
    @jakarta.annotation.Nullable
    public Integer getTaken() {
        return this.taken;
    }
    /**
     * Gets the title property value. `Taken`, or `Refused: nothing was taken`.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getTitle() {
        return this.title;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeCollectionOfObjectValues("problems", this.getProblems());
        writer.writeIntegerValue("taken", this.getTaken());
        writer.writeStringValue("title", this.getTitle());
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
     * Sets the problems property value. On a 400, one entry per refused event.
     * @param value Value to set for the problems property.
     */
    public void setProblems(@jakarta.annotation.Nullable final java.util.List<IngestedProblems> value) {
        this.problems = value;
    }
    /**
     * Sets the taken property value. How many events were taken: 0 on a 400.
     * @param value Value to set for the taken property.
     */
    public void setTaken(@jakarta.annotation.Nullable final Integer value) {
        this.taken = value;
    }
    /**
     * Sets the title property value. `Taken`, or `Refused: nothing was taken`.
     * @param value Value to set for the title property.
     */
    public void setTitle(@jakarta.annotation.Nullable final String value) {
        this.title = value;
    }
}
