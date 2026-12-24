package com.qloudpulse.api.generated.v1.events;

import com.microsoft.kiota.ApiException;
import com.microsoft.kiota.serialization.AdditionalDataHolder;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
@jakarta.annotation.Generated("com.microsoft.kiota")
public class Ingested400Error extends ApiException implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * This case: what was refused and what to change.
     */
    private String detail;
    /**
     * The path that was asked for.
     */
    private String instance;
    /**
     * On a 400, one entry per refused event.
     */
    private java.util.List<Ingested400ErrorProblems> problems;
    /**
     * On `POST /v1/estimates`, each reason the request was refused, on its own.
     */
    private java.util.List<String> reasons;
    /**
     * The HTTP status code.
     */
    private Integer status;
    /**
     * How many events were taken: 0 on a 400.
     */
    private Integer taken;
    /**
     * What went wrong, short and the same for every case of it.
     */
    private String title;
    /**
     * What kind of refusal it is: a URI from `components.x-problems`, each an anchor on the API reference that says what it means. Tell refusals apart by it, not by `title`. A type keeps its meaning; new ones may be added, so handle one you do not know by its `status`.
     */
    private String type;
    /**
     * Instantiates a new {@link Ingested400Error} and sets the default values.
     */
    public Ingested400Error() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link Ingested400Error}
     */
    @jakarta.annotation.Nonnull
    public static Ingested400Error createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new Ingested400Error();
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
     * Gets the detail property value. This case: what was refused and what to change.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getDetail() {
        return this.detail;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(8);
        deserializerMap.put("detail", (n) -> { this.setDetail(n.getStringValue()); });
        deserializerMap.put("instance", (n) -> { this.setInstance(n.getStringValue()); });
        deserializerMap.put("problems", (n) -> { this.setProblems(n.getCollectionOfObjectValues(Ingested400ErrorProblems::createFromDiscriminatorValue)); });
        deserializerMap.put("reasons", (n) -> { this.setReasons(n.getCollectionOfPrimitiveValues(String.class)); });
        deserializerMap.put("status", (n) -> { this.setStatus(n.getIntegerValue()); });
        deserializerMap.put("taken", (n) -> { this.setTaken(n.getIntegerValue()); });
        deserializerMap.put("title", (n) -> { this.setTitle(n.getStringValue()); });
        deserializerMap.put("type", (n) -> { this.setType(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the instance property value. The path that was asked for.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getInstance() {
        return this.instance;
    }
    /**
     * The primary error message.
     * @return a {@link String}
     */
    @jakarta.annotation.Nonnull
    @Override
    public String getMessage() {
        return super.getMessage();
    }
    /**
     * Gets the problems property value. On a 400, one entry per refused event.
     * @return a {@link java.util.List<Ingested400ErrorProblems>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<Ingested400ErrorProblems> getProblems() {
        return this.problems;
    }
    /**
     * Gets the reasons property value. On `POST /v1/estimates`, each reason the request was refused, on its own.
     * @return a {@link java.util.List<String>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<String> getReasons() {
        return this.reasons;
    }
    /**
     * Gets the status property value. The HTTP status code.
     * @return a {@link Integer}
     */
    @jakarta.annotation.Nullable
    public Integer getStatus() {
        return this.status;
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
     * Gets the title property value. What went wrong, short and the same for every case of it.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getTitle() {
        return this.title;
    }
    /**
     * Gets the type property value. What kind of refusal it is: a URI from `components.x-problems`, each an anchor on the API reference that says what it means. Tell refusals apart by it, not by `title`. A type keeps its meaning; new ones may be added, so handle one you do not know by its `status`.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getType() {
        return this.type;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeStringValue("detail", this.getDetail());
        writer.writeStringValue("instance", this.getInstance());
        writer.writeCollectionOfObjectValues("problems", this.getProblems());
        writer.writeCollectionOfPrimitiveValues("reasons", this.getReasons());
        writer.writeIntegerValue("status", this.getStatus());
        writer.writeIntegerValue("taken", this.getTaken());
        writer.writeStringValue("title", this.getTitle());
        writer.writeStringValue("type", this.getType());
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
     * Sets the detail property value. This case: what was refused and what to change.
     * @param value Value to set for the detail property.
     */
    public void setDetail(@jakarta.annotation.Nullable final String value) {
        this.detail = value;
    }
    /**
     * Sets the instance property value. The path that was asked for.
     * @param value Value to set for the instance property.
     */
    public void setInstance(@jakarta.annotation.Nullable final String value) {
        this.instance = value;
    }
    /**
     * Sets the problems property value. On a 400, one entry per refused event.
     * @param value Value to set for the problems property.
     */
    public void setProblems(@jakarta.annotation.Nullable final java.util.List<Ingested400ErrorProblems> value) {
        this.problems = value;
    }
    /**
     * Sets the reasons property value. On `POST /v1/estimates`, each reason the request was refused, on its own.
     * @param value Value to set for the reasons property.
     */
    public void setReasons(@jakarta.annotation.Nullable final java.util.List<String> value) {
        this.reasons = value;
    }
    /**
     * Sets the status property value. The HTTP status code.
     * @param value Value to set for the status property.
     */
    public void setStatus(@jakarta.annotation.Nullable final Integer value) {
        this.status = value;
    }
    /**
     * Sets the taken property value. How many events were taken: 0 on a 400.
     * @param value Value to set for the taken property.
     */
    public void setTaken(@jakarta.annotation.Nullable final Integer value) {
        this.taken = value;
    }
    /**
     * Sets the title property value. What went wrong, short and the same for every case of it.
     * @param value Value to set for the title property.
     */
    public void setTitle(@jakarta.annotation.Nullable final String value) {
        this.title = value;
    }
    /**
     * Sets the type property value. What kind of refusal it is: a URI from `components.x-problems`, each an anchor on the API reference that says what it means. Tell refusals apart by it, not by `title`. A type keeps its meaning; new ones may be added, so handle one you do not know by its `status`.
     * @param value Value to set for the type property.
     */
    public void setType(@jakarta.annotation.Nullable final String value) {
        this.type = value;
    }
}
