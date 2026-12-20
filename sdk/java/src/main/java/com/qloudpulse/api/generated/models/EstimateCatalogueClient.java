package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * The qloudpulse-stack releases this install expects. An older client than latest says a newer one is out; the endpoint refuses one below minimum.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class EstimateCatalogueClient implements Parsable {
    /**
     * The download property
     */
    private String download;
    /**
     * The latest property
     */
    private String latest;
    /**
     * The minimum property
     */
    private String minimum;
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link EstimateCatalogueClient}
     */
    @jakarta.annotation.Nonnull
    public static EstimateCatalogueClient createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new EstimateCatalogueClient();
    }
    /**
     * Gets the download property value. The download property
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getDownload() {
        return this.download;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(3);
        deserializerMap.put("download", (n) -> { this.setDownload(n.getStringValue()); });
        deserializerMap.put("latest", (n) -> { this.setLatest(n.getStringValue()); });
        deserializerMap.put("minimum", (n) -> { this.setMinimum(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the latest property value. The latest property
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getLatest() {
        return this.latest;
    }
    /**
     * Gets the minimum property value. The minimum property
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getMinimum() {
        return this.minimum;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeStringValue("download", this.getDownload());
        writer.writeStringValue("latest", this.getLatest());
        writer.writeStringValue("minimum", this.getMinimum());
    }
    /**
     * Sets the download property value. The download property
     * @param value Value to set for the download property.
     */
    public void setDownload(@jakarta.annotation.Nullable final String value) {
        this.download = value;
    }
    /**
     * Sets the latest property value. The latest property
     * @param value Value to set for the latest property.
     */
    public void setLatest(@jakarta.annotation.Nullable final String value) {
        this.latest = value;
    }
    /**
     * Sets the minimum property value. The minimum property
     * @param value Value to set for the minimum property.
     */
    public void setMinimum(@jakarta.annotation.Nullable final String value) {
        this.minimum = value;
    }
}
