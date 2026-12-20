package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import com.microsoft.kiota.serialization.UntypedNode;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * POST /api/report/public/estimates/catalogue: the resource types the client found in a preview or a plan, type names only. Open without a token.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class EstimateCatalogueQuestion implements Parsable {
    /**
     * The formatVersion property
     */
    private UntypedNode formatVersion;
    /**
     * What the types were read from; pulumi when left out. With terraform or opentofu the types are a plan&apos;s, such as aws_db_instance, and the answer is in a plan&apos;s names: each type, and its attributes and references in snake_case.
     */
    private EstimateCatalogueQuestionTool tool;
    /**
     * The types property
     */
    private java.util.List<String> types;
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link EstimateCatalogueQuestion}
     */
    @jakarta.annotation.Nonnull
    public static EstimateCatalogueQuestion createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new EstimateCatalogueQuestion();
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(3);
        deserializerMap.put("formatVersion", (n) -> { this.setFormatVersion(n.getObjectValue(UntypedNode::createFromDiscriminatorValue)); });
        deserializerMap.put("tool", (n) -> { this.setTool(n.getEnumValue(EstimateCatalogueQuestionTool::forValue)); });
        deserializerMap.put("types", (n) -> { this.setTypes(n.getCollectionOfPrimitiveValues(String.class)); });
        return deserializerMap;
    }
    /**
     * Gets the formatVersion property value. The formatVersion property
     * @return a {@link UntypedNode}
     */
    @jakarta.annotation.Nullable
    public UntypedNode getFormatVersion() {
        return this.formatVersion;
    }
    /**
     * Gets the tool property value. What the types were read from; pulumi when left out. With terraform or opentofu the types are a plan&apos;s, such as aws_db_instance, and the answer is in a plan&apos;s names: each type, and its attributes and references in snake_case.
     * @return a {@link EstimateCatalogueQuestionTool}
     */
    @jakarta.annotation.Nullable
    public EstimateCatalogueQuestionTool getTool() {
        return this.tool;
    }
    /**
     * Gets the types property value. The types property
     * @return a {@link java.util.List<String>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<String> getTypes() {
        return this.types;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeObjectValue("formatVersion", this.getFormatVersion());
        writer.writeEnumValue("tool", this.getTool());
        writer.writeCollectionOfPrimitiveValues("types", this.getTypes());
    }
    /**
     * Sets the formatVersion property value. The formatVersion property
     * @param value Value to set for the formatVersion property.
     */
    public void setFormatVersion(@jakarta.annotation.Nullable final UntypedNode value) {
        this.formatVersion = value;
    }
    /**
     * Sets the tool property value. What the types were read from; pulumi when left out. With terraform or opentofu the types are a plan&apos;s, such as aws_db_instance, and the answer is in a plan&apos;s names: each type, and its attributes and references in snake_case.
     * @param value Value to set for the tool property.
     */
    public void setTool(@jakarta.annotation.Nullable final EstimateCatalogueQuestionTool value) {
        this.tool = value;
    }
    /**
     * Sets the types property value. The types property
     * @param value Value to set for the types property.
     */
    public void setTypes(@jakarta.annotation.Nullable final java.util.List<String> value) {
        this.types = value;
    }
}
