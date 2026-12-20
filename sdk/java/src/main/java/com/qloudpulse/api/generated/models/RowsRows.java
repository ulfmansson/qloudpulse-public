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
public class RowsRows implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * The start of the row&apos;s hour, day, week or month.
     */
    private OffsetDateTime bucket;
    /**
     * The row&apos;s value of each column grouped by.
     */
    private RowsRowsDimensions dimensions;
    /**
     * Each measure as a decimal string; one with no value is left out.
     */
    private RowsRowsMeasures measures;
    /**
     * Instantiates a new {@link RowsRows} and sets the default values.
     */
    public RowsRows() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link RowsRows}
     */
    @jakarta.annotation.Nonnull
    public static RowsRows createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new RowsRows();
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
     * Gets the bucket property value. The start of the row&apos;s hour, day, week or month.
     * @return a {@link OffsetDateTime}
     */
    @jakarta.annotation.Nullable
    public OffsetDateTime getBucket() {
        return this.bucket;
    }
    /**
     * Gets the dimensions property value. The row&apos;s value of each column grouped by.
     * @return a {@link RowsRowsDimensions}
     */
    @jakarta.annotation.Nullable
    public RowsRowsDimensions getDimensions() {
        return this.dimensions;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(3);
        deserializerMap.put("bucket", (n) -> { this.setBucket(n.getOffsetDateTimeValue()); });
        deserializerMap.put("dimensions", (n) -> { this.setDimensions(n.getObjectValue(RowsRowsDimensions::createFromDiscriminatorValue)); });
        deserializerMap.put("measures", (n) -> { this.setMeasures(n.getObjectValue(RowsRowsMeasures::createFromDiscriminatorValue)); });
        return deserializerMap;
    }
    /**
     * Gets the measures property value. Each measure as a decimal string; one with no value is left out.
     * @return a {@link RowsRowsMeasures}
     */
    @jakarta.annotation.Nullable
    public RowsRowsMeasures getMeasures() {
        return this.measures;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeOffsetDateTimeValue("bucket", this.getBucket());
        writer.writeObjectValue("dimensions", this.getDimensions());
        writer.writeObjectValue("measures", this.getMeasures());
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
     * Sets the bucket property value. The start of the row&apos;s hour, day, week or month.
     * @param value Value to set for the bucket property.
     */
    public void setBucket(@jakarta.annotation.Nullable final OffsetDateTime value) {
        this.bucket = value;
    }
    /**
     * Sets the dimensions property value. The row&apos;s value of each column grouped by.
     * @param value Value to set for the dimensions property.
     */
    public void setDimensions(@jakarta.annotation.Nullable final RowsRowsDimensions value) {
        this.dimensions = value;
    }
    /**
     * Sets the measures property value. Each measure as a decimal string; one with no value is left out.
     * @param value Value to set for the measures property.
     */
    public void setMeasures(@jakarta.annotation.Nullable final RowsRowsMeasures value) {
        this.measures = value;
    }
}
