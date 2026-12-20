package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
@jakarta.annotation.Generated("com.microsoft.kiota")
public class EstimateNote implements Parsable {
    /**
     * saving: a cheaper choice from the savings catalogue. usage: what an existing resource used. info: anything else.
     */
    private EstimateNoteKind kind;
    /**
     * The monthlySaving property
     */
    private Double monthlySaving;
    /**
     * The recommendation type&apos;s risk (docs/adr/0116).
     */
    private EstimateNoteRisk risk;
    /**
     * The text property
     */
    private String text;
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link EstimateNote}
     */
    @jakarta.annotation.Nonnull
    public static EstimateNote createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new EstimateNote();
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(4);
        deserializerMap.put("kind", (n) -> { this.setKind(n.getEnumValue(EstimateNoteKind::forValue)); });
        deserializerMap.put("monthlySaving", (n) -> { this.setMonthlySaving(n.getDoubleValue()); });
        deserializerMap.put("risk", (n) -> { this.setRisk(n.getEnumValue(EstimateNoteRisk::forValue)); });
        deserializerMap.put("text", (n) -> { this.setText(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the kind property value. saving: a cheaper choice from the savings catalogue. usage: what an existing resource used. info: anything else.
     * @return a {@link EstimateNoteKind}
     */
    @jakarta.annotation.Nullable
    public EstimateNoteKind getKind() {
        return this.kind;
    }
    /**
     * Gets the monthlySaving property value. The monthlySaving property
     * @return a {@link Double}
     */
    @jakarta.annotation.Nullable
    public Double getMonthlySaving() {
        return this.monthlySaving;
    }
    /**
     * Gets the risk property value. The recommendation type&apos;s risk (docs/adr/0116).
     * @return a {@link EstimateNoteRisk}
     */
    @jakarta.annotation.Nullable
    public EstimateNoteRisk getRisk() {
        return this.risk;
    }
    /**
     * Gets the text property value. The text property
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getText() {
        return this.text;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeEnumValue("kind", this.getKind());
        writer.writeDoubleValue("monthlySaving", this.getMonthlySaving());
        writer.writeEnumValue("risk", this.getRisk());
        writer.writeStringValue("text", this.getText());
    }
    /**
     * Sets the kind property value. saving: a cheaper choice from the savings catalogue. usage: what an existing resource used. info: anything else.
     * @param value Value to set for the kind property.
     */
    public void setKind(@jakarta.annotation.Nullable final EstimateNoteKind value) {
        this.kind = value;
    }
    /**
     * Sets the monthlySaving property value. The monthlySaving property
     * @param value Value to set for the monthlySaving property.
     */
    public void setMonthlySaving(@jakarta.annotation.Nullable final Double value) {
        this.monthlySaving = value;
    }
    /**
     * Sets the risk property value. The recommendation type&apos;s risk (docs/adr/0116).
     * @param value Value to set for the risk property.
     */
    public void setRisk(@jakarta.annotation.Nullable final EstimateNoteRisk value) {
        this.risk = value;
    }
    /**
     * Sets the text property value. The text property
     * @param value Value to set for the text property.
     */
    public void setText(@jakarta.annotation.Nullable final String value) {
        this.text = value;
    }
}
