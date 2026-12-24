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
 * A report&apos;s rows for a window, oldest first, then by their dimensions in the order asked, so the same question gets the same answer.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class Rows implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * The columns the rows are grouped by, as asked.
     */
    private java.util.List<String> dimensions;
    /**
     * The window&apos;s start, as asked.
     */
    private OffsetDateTime from;
    /**
     * How long each row&apos;s bucket is. More values may be added in /v1: treat one you do not know as the grain you asked for.
     */
    private String grain;
    /**
     * What each row holds, in the report&apos;s order.
     */
    private java.util.List<Measure> measures;
    /**
     * The report&apos;s id.
     */
    private String report;
    /**
     * The rows. A row with no value for a measure leaves it out.
     */
    private java.util.List<RowsRows> rows;
    /**
     * The window&apos;s end, as asked.
     */
    private OffsetDateTime to;
    /**
     * True when the window held more rows than `limit`: this is not all of it.
     */
    private Boolean truncated;
    /**
     * Instantiates a new {@link Rows} and sets the default values.
     */
    public Rows() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link Rows}
     */
    @jakarta.annotation.Nonnull
    public static Rows createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new Rows();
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
     * Gets the dimensions property value. The columns the rows are grouped by, as asked.
     * @return a {@link java.util.List<String>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<String> getDimensions() {
        return this.dimensions;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(8);
        deserializerMap.put("dimensions", (n) -> { this.setDimensions(n.getCollectionOfPrimitiveValues(String.class)); });
        deserializerMap.put("from", (n) -> { this.setFrom(n.getOffsetDateTimeValue()); });
        deserializerMap.put("grain", (n) -> { this.setGrain(n.getStringValue()); });
        deserializerMap.put("measures", (n) -> { this.setMeasures(n.getCollectionOfObjectValues(Measure::createFromDiscriminatorValue)); });
        deserializerMap.put("report", (n) -> { this.setReport(n.getStringValue()); });
        deserializerMap.put("rows", (n) -> { this.setRows(n.getCollectionOfObjectValues(RowsRows::createFromDiscriminatorValue)); });
        deserializerMap.put("to", (n) -> { this.setTo(n.getOffsetDateTimeValue()); });
        deserializerMap.put("truncated", (n) -> { this.setTruncated(n.getBooleanValue()); });
        return deserializerMap;
    }
    /**
     * Gets the from property value. The window&apos;s start, as asked.
     * @return a {@link OffsetDateTime}
     */
    @jakarta.annotation.Nullable
    public OffsetDateTime getFrom() {
        return this.from;
    }
    /**
     * Gets the grain property value. How long each row&apos;s bucket is. More values may be added in /v1: treat one you do not know as the grain you asked for.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getGrain() {
        return this.grain;
    }
    /**
     * Gets the measures property value. What each row holds, in the report&apos;s order.
     * @return a {@link java.util.List<Measure>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<Measure> getMeasures() {
        return this.measures;
    }
    /**
     * Gets the report property value. The report&apos;s id.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getReport() {
        return this.report;
    }
    /**
     * Gets the rows property value. The rows. A row with no value for a measure leaves it out.
     * @return a {@link java.util.List<RowsRows>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<RowsRows> getRows() {
        return this.rows;
    }
    /**
     * Gets the to property value. The window&apos;s end, as asked.
     * @return a {@link OffsetDateTime}
     */
    @jakarta.annotation.Nullable
    public OffsetDateTime getTo() {
        return this.to;
    }
    /**
     * Gets the truncated property value. True when the window held more rows than `limit`: this is not all of it.
     * @return a {@link Boolean}
     */
    @jakarta.annotation.Nullable
    public Boolean getTruncated() {
        return this.truncated;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeCollectionOfPrimitiveValues("dimensions", this.getDimensions());
        writer.writeOffsetDateTimeValue("from", this.getFrom());
        writer.writeStringValue("grain", this.getGrain());
        writer.writeCollectionOfObjectValues("measures", this.getMeasures());
        writer.writeStringValue("report", this.getReport());
        writer.writeCollectionOfObjectValues("rows", this.getRows());
        writer.writeOffsetDateTimeValue("to", this.getTo());
        writer.writeBooleanValue("truncated", this.getTruncated());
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
     * Sets the dimensions property value. The columns the rows are grouped by, as asked.
     * @param value Value to set for the dimensions property.
     */
    public void setDimensions(@jakarta.annotation.Nullable final java.util.List<String> value) {
        this.dimensions = value;
    }
    /**
     * Sets the from property value. The window&apos;s start, as asked.
     * @param value Value to set for the from property.
     */
    public void setFrom(@jakarta.annotation.Nullable final OffsetDateTime value) {
        this.from = value;
    }
    /**
     * Sets the grain property value. How long each row&apos;s bucket is. More values may be added in /v1: treat one you do not know as the grain you asked for.
     * @param value Value to set for the grain property.
     */
    public void setGrain(@jakarta.annotation.Nullable final String value) {
        this.grain = value;
    }
    /**
     * Sets the measures property value. What each row holds, in the report&apos;s order.
     * @param value Value to set for the measures property.
     */
    public void setMeasures(@jakarta.annotation.Nullable final java.util.List<Measure> value) {
        this.measures = value;
    }
    /**
     * Sets the report property value. The report&apos;s id.
     * @param value Value to set for the report property.
     */
    public void setReport(@jakarta.annotation.Nullable final String value) {
        this.report = value;
    }
    /**
     * Sets the rows property value. The rows. A row with no value for a measure leaves it out.
     * @param value Value to set for the rows property.
     */
    public void setRows(@jakarta.annotation.Nullable final java.util.List<RowsRows> value) {
        this.rows = value;
    }
    /**
     * Sets the to property value. The window&apos;s end, as asked.
     * @param value Value to set for the to property.
     */
    public void setTo(@jakarta.annotation.Nullable final OffsetDateTime value) {
        this.to = value;
    }
    /**
     * Sets the truncated property value. True when the window held more rows than `limit`: this is not all of it.
     * @param value Value to set for the truncated property.
     */
    public void setTruncated(@jakarta.annotation.Nullable final Boolean value) {
        this.truncated = value;
    }
}
