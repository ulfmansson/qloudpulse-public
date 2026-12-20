package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.AdditionalDataHolder;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.time.LocalDate;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
@jakarta.annotation.Generated("com.microsoft.kiota")
public class CostsComplete implements AdditionalDataHolder, Parsable {
    /**
     * Stores additional data not described in the OpenAPI description found when deserializing. Can be used for serialization as well.
     */
    private Map<String, Object> additionalData;
    /**
     * The provider&apos;s catalogue key, as on a row.
     */
    private String provider;
    /**
     * The ProviderName property
     */
    private String providerName;
    /**
     * The through property
     */
    private LocalDate through;
    /**
     * Instantiates a new {@link CostsComplete} and sets the default values.
     */
    public CostsComplete() {
        this.setAdditionalData(new HashMap<>());
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link CostsComplete}
     */
    @jakarta.annotation.Nonnull
    public static CostsComplete createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new CostsComplete();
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
        deserializerMap.put("provider", (n) -> { this.setProvider(n.getStringValue()); });
        deserializerMap.put("ProviderName", (n) -> { this.setProviderName(n.getStringValue()); });
        deserializerMap.put("through", (n) -> { this.setThrough(n.getLocalDateValue()); });
        return deserializerMap;
    }
    /**
     * Gets the provider property value. The provider&apos;s catalogue key, as on a row.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getProvider() {
        return this.provider;
    }
    /**
     * Gets the ProviderName property value. The ProviderName property
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getProviderName() {
        return this.providerName;
    }
    /**
     * Gets the through property value. The through property
     * @return a {@link LocalDate}
     */
    @jakarta.annotation.Nullable
    public LocalDate getThrough() {
        return this.through;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeStringValue("provider", this.getProvider());
        writer.writeStringValue("ProviderName", this.getProviderName());
        writer.writeLocalDateValue("through", this.getThrough());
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
     * Sets the provider property value. The provider&apos;s catalogue key, as on a row.
     * @param value Value to set for the provider property.
     */
    public void setProvider(@jakarta.annotation.Nullable final String value) {
        this.provider = value;
    }
    /**
     * Sets the ProviderName property value. The ProviderName property
     * @param value Value to set for the ProviderName property.
     */
    public void setProviderName(@jakarta.annotation.Nullable final String value) {
        this.providerName = value;
    }
    /**
     * Sets the through property value. The through property
     * @param value Value to set for the through property.
     */
    public void setThrough(@jakarta.annotation.Nullable final LocalDate value) {
        this.through = value;
    }
}
