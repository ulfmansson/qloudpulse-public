package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import com.microsoft.kiota.serialization.UntypedNode;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * The answer to a catalogueQuestion: of the types asked, those the endpoint prices and the attributes the client sends for each, the providers whose other types are counted as not priced, and the client versions. Also what --catalogue reads from a file.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class EstimateCatalogue implements Parsable {
    /**
     * The qloudpulse-stack releases this install expects. An older client than latest says a newer one is out; the endpoint refuses one below minimum.
     */
    private EstimateCatalogueClient client;
    /**
     * The description property
     */
    private String description;
    /**
     * The formatVersion property
     */
    private UntypedNode formatVersion;
    /**
     * Of the types asked, those AWS charges nothing for of their own, with why, from AWS&apos;s pricing pages. The client counts them as no cost: not sent, and not under notPriced.
     */
    private java.util.List<EstimateCatalogueFree> free;
    /**
     * Pulumi packages, such as aws, whose types outside the list are counted under notPriced. For a plan, the provider&apos;s type, the last part of its address: aws for registry.terraform.io/hashicorp/aws.
     */
    private java.util.List<String> providers;
    /**
     * The types property
     */
    private java.util.List<EstimateCatalogueTypes> types;
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link EstimateCatalogue}
     */
    @jakarta.annotation.Nonnull
    public static EstimateCatalogue createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new EstimateCatalogue();
    }
    /**
     * Gets the client property value. The qloudpulse-stack releases this install expects. An older client than latest says a newer one is out; the endpoint refuses one below minimum.
     * @return a {@link EstimateCatalogueClient}
     */
    @jakarta.annotation.Nullable
    public EstimateCatalogueClient getClient() {
        return this.client;
    }
    /**
     * Gets the description property value. The description property
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getDescription() {
        return this.description;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(6);
        deserializerMap.put("client", (n) -> { this.setClient(n.getObjectValue(EstimateCatalogueClient::createFromDiscriminatorValue)); });
        deserializerMap.put("description", (n) -> { this.setDescription(n.getStringValue()); });
        deserializerMap.put("formatVersion", (n) -> { this.setFormatVersion(n.getObjectValue(UntypedNode::createFromDiscriminatorValue)); });
        deserializerMap.put("free", (n) -> { this.setFree(n.getCollectionOfObjectValues(EstimateCatalogueFree::createFromDiscriminatorValue)); });
        deserializerMap.put("providers", (n) -> { this.setProviders(n.getCollectionOfPrimitiveValues(String.class)); });
        deserializerMap.put("types", (n) -> { this.setTypes(n.getCollectionOfObjectValues(EstimateCatalogueTypes::createFromDiscriminatorValue)); });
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
     * Gets the free property value. Of the types asked, those AWS charges nothing for of their own, with why, from AWS&apos;s pricing pages. The client counts them as no cost: not sent, and not under notPriced.
     * @return a {@link java.util.List<EstimateCatalogueFree>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<EstimateCatalogueFree> getFree() {
        return this.free;
    }
    /**
     * Gets the providers property value. Pulumi packages, such as aws, whose types outside the list are counted under notPriced. For a plan, the provider&apos;s type, the last part of its address: aws for registry.terraform.io/hashicorp/aws.
     * @return a {@link java.util.List<String>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<String> getProviders() {
        return this.providers;
    }
    /**
     * Gets the types property value. The types property
     * @return a {@link java.util.List<EstimateCatalogueTypes>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<EstimateCatalogueTypes> getTypes() {
        return this.types;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeObjectValue("client", this.getClient());
        writer.writeStringValue("description", this.getDescription());
        writer.writeObjectValue("formatVersion", this.getFormatVersion());
        writer.writeCollectionOfObjectValues("free", this.getFree());
        writer.writeCollectionOfPrimitiveValues("providers", this.getProviders());
        writer.writeCollectionOfObjectValues("types", this.getTypes());
    }
    /**
     * Sets the client property value. The qloudpulse-stack releases this install expects. An older client than latest says a newer one is out; the endpoint refuses one below minimum.
     * @param value Value to set for the client property.
     */
    public void setClient(@jakarta.annotation.Nullable final EstimateCatalogueClient value) {
        this.client = value;
    }
    /**
     * Sets the description property value. The description property
     * @param value Value to set for the description property.
     */
    public void setDescription(@jakarta.annotation.Nullable final String value) {
        this.description = value;
    }
    /**
     * Sets the formatVersion property value. The formatVersion property
     * @param value Value to set for the formatVersion property.
     */
    public void setFormatVersion(@jakarta.annotation.Nullable final UntypedNode value) {
        this.formatVersion = value;
    }
    /**
     * Sets the free property value. Of the types asked, those AWS charges nothing for of their own, with why, from AWS&apos;s pricing pages. The client counts them as no cost: not sent, and not under notPriced.
     * @param value Value to set for the free property.
     */
    public void setFree(@jakarta.annotation.Nullable final java.util.List<EstimateCatalogueFree> value) {
        this.free = value;
    }
    /**
     * Sets the providers property value. Pulumi packages, such as aws, whose types outside the list are counted under notPriced. For a plan, the provider&apos;s type, the last part of its address: aws for registry.terraform.io/hashicorp/aws.
     * @param value Value to set for the providers property.
     */
    public void setProviders(@jakarta.annotation.Nullable final java.util.List<String> value) {
        this.providers = value;
    }
    /**
     * Sets the types property value. The types property
     * @param value Value to set for the types property.
     */
    public void setTypes(@jakarta.annotation.Nullable final java.util.List<EstimateCatalogueTypes> value) {
        this.types = value;
    }
}
