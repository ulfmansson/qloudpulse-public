package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
@jakarta.annotation.Generated("com.microsoft.kiota")
public class EstimateCatalogueTypes implements Parsable {
    /**
     * The paths that set its price, up to four steps: a.b takes b from the object a, or from every object in the list a.
     */
    private java.util.List<String> attributes;
    /**
     * What the comment calls it.
     */
    private String label;
    /**
     * Attributes whose value is another resource, sent as that resource&apos;s key under references.
     */
    private java.util.List<String> references;
    /**
     * The type property
     */
    private String type;
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link EstimateCatalogueTypes}
     */
    @jakarta.annotation.Nonnull
    public static EstimateCatalogueTypes createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new EstimateCatalogueTypes();
    }
    /**
     * Gets the attributes property value. The paths that set its price, up to four steps: a.b takes b from the object a, or from every object in the list a.
     * @return a {@link java.util.List<String>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<String> getAttributes() {
        return this.attributes;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(4);
        deserializerMap.put("attributes", (n) -> { this.setAttributes(n.getCollectionOfPrimitiveValues(String.class)); });
        deserializerMap.put("label", (n) -> { this.setLabel(n.getStringValue()); });
        deserializerMap.put("references", (n) -> { this.setReferences(n.getCollectionOfPrimitiveValues(String.class)); });
        deserializerMap.put("type", (n) -> { this.setType(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the label property value. What the comment calls it.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getLabel() {
        return this.label;
    }
    /**
     * Gets the references property value. Attributes whose value is another resource, sent as that resource&apos;s key under references.
     * @return a {@link java.util.List<String>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<String> getReferences() {
        return this.references;
    }
    /**
     * Gets the type property value. The type property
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
        writer.writeCollectionOfPrimitiveValues("attributes", this.getAttributes());
        writer.writeStringValue("label", this.getLabel());
        writer.writeCollectionOfPrimitiveValues("references", this.getReferences());
        writer.writeStringValue("type", this.getType());
    }
    /**
     * Sets the attributes property value. The paths that set its price, up to four steps: a.b takes b from the object a, or from every object in the list a.
     * @param value Value to set for the attributes property.
     */
    public void setAttributes(@jakarta.annotation.Nullable final java.util.List<String> value) {
        this.attributes = value;
    }
    /**
     * Sets the label property value. What the comment calls it.
     * @param value Value to set for the label property.
     */
    public void setLabel(@jakarta.annotation.Nullable final String value) {
        this.label = value;
    }
    /**
     * Sets the references property value. Attributes whose value is another resource, sent as that resource&apos;s key under references.
     * @param value Value to set for the references property.
     */
    public void setReferences(@jakarta.annotation.Nullable final java.util.List<String> value) {
        this.references = value;
    }
    /**
     * Sets the type property value. The type property
     * @param value Value to set for the type property.
     */
    public void setType(@jakarta.annotation.Nullable final String value) {
        this.type = value;
    }
}
