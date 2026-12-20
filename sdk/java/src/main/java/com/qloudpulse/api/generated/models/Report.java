package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.AdditionalDataHolder;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * A report your company can read: what its rows can be grouped by, and what they hold.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class Report implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * What its rows can be grouped by (`groupBy`) and filtered on (`filter`, `exclude`). Columns follow the report&apos;s definition and may change with it.
     */
    private java.util.List<ReportDimensions> dimensions;
    /**
     * The heading the app lists it under.
     */
    private String group;
    /**
     * Its id, for `GET /v1/reports/{report}`. Ids follow the app&apos;s reports, which are published as qloudpulse adds and improves them: one may be renamed or removed, so read the list rather than keep ids.
     */
    private String id;
    /**
     * What its rows hold, each with its unit. Columns follow the report&apos;s definition and may change with it.
     */
    private java.util.List<Measure> measures;
    /**
     * True while its figures may still change, such as before the bill holds the day.
     */
    private Boolean provisional;
    /**
     * What it shows, in a sentence.
     */
    private String summary;
    /**
     * Its name in the app.
     */
    private String title;
    /**
     * Instantiates a new {@link Report} and sets the default values.
     */
    public Report() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link Report}
     */
    @jakarta.annotation.Nonnull
    public static Report createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new Report();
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
     * Gets the dimensions property value. What its rows can be grouped by (`groupBy`) and filtered on (`filter`, `exclude`). Columns follow the report&apos;s definition and may change with it.
     * @return a {@link java.util.List<ReportDimensions>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<ReportDimensions> getDimensions() {
        return this.dimensions;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(7);
        deserializerMap.put("dimensions", (n) -> { this.setDimensions(n.getCollectionOfObjectValues(ReportDimensions::createFromDiscriminatorValue)); });
        deserializerMap.put("group", (n) -> { this.setGroup(n.getStringValue()); });
        deserializerMap.put("id", (n) -> { this.setId(n.getStringValue()); });
        deserializerMap.put("measures", (n) -> { this.setMeasures(n.getCollectionOfObjectValues(Measure::createFromDiscriminatorValue)); });
        deserializerMap.put("provisional", (n) -> { this.setProvisional(n.getBooleanValue()); });
        deserializerMap.put("summary", (n) -> { this.setSummary(n.getStringValue()); });
        deserializerMap.put("title", (n) -> { this.setTitle(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the group property value. The heading the app lists it under.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getGroup() {
        return this.group;
    }
    /**
     * Gets the id property value. Its id, for `GET /v1/reports/{report}`. Ids follow the app&apos;s reports, which are published as qloudpulse adds and improves them: one may be renamed or removed, so read the list rather than keep ids.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getId() {
        return this.id;
    }
    /**
     * Gets the measures property value. What its rows hold, each with its unit. Columns follow the report&apos;s definition and may change with it.
     * @return a {@link java.util.List<Measure>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<Measure> getMeasures() {
        return this.measures;
    }
    /**
     * Gets the provisional property value. True while its figures may still change, such as before the bill holds the day.
     * @return a {@link Boolean}
     */
    @jakarta.annotation.Nullable
    public Boolean getProvisional() {
        return this.provisional;
    }
    /**
     * Gets the summary property value. What it shows, in a sentence.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getSummary() {
        return this.summary;
    }
    /**
     * Gets the title property value. Its name in the app.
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
        writer.writeCollectionOfObjectValues("dimensions", this.getDimensions());
        writer.writeStringValue("group", this.getGroup());
        writer.writeStringValue("id", this.getId());
        writer.writeCollectionOfObjectValues("measures", this.getMeasures());
        writer.writeBooleanValue("provisional", this.getProvisional());
        writer.writeStringValue("summary", this.getSummary());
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
     * Sets the dimensions property value. What its rows can be grouped by (`groupBy`) and filtered on (`filter`, `exclude`). Columns follow the report&apos;s definition and may change with it.
     * @param value Value to set for the dimensions property.
     */
    public void setDimensions(@jakarta.annotation.Nullable final java.util.List<ReportDimensions> value) {
        this.dimensions = value;
    }
    /**
     * Sets the group property value. The heading the app lists it under.
     * @param value Value to set for the group property.
     */
    public void setGroup(@jakarta.annotation.Nullable final String value) {
        this.group = value;
    }
    /**
     * Sets the id property value. Its id, for `GET /v1/reports/{report}`. Ids follow the app&apos;s reports, which are published as qloudpulse adds and improves them: one may be renamed or removed, so read the list rather than keep ids.
     * @param value Value to set for the id property.
     */
    public void setId(@jakarta.annotation.Nullable final String value) {
        this.id = value;
    }
    /**
     * Sets the measures property value. What its rows hold, each with its unit. Columns follow the report&apos;s definition and may change with it.
     * @param value Value to set for the measures property.
     */
    public void setMeasures(@jakarta.annotation.Nullable final java.util.List<Measure> value) {
        this.measures = value;
    }
    /**
     * Sets the provisional property value. True while its figures may still change, such as before the bill holds the day.
     * @param value Value to set for the provisional property.
     */
    public void setProvisional(@jakarta.annotation.Nullable final Boolean value) {
        this.provisional = value;
    }
    /**
     * Sets the summary property value. What it shows, in a sentence.
     * @param value Value to set for the summary property.
     */
    public void setSummary(@jakarta.annotation.Nullable final String value) {
        this.summary = value;
    }
    /**
     * Sets the title property value. Its name in the app.
     * @param value Value to set for the title property.
     */
    public void setTitle(@jakarta.annotation.Nullable final String value) {
        this.title = value;
    }
}
