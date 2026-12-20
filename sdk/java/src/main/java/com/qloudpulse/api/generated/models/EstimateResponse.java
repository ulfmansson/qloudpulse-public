package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import com.microsoft.kiota.serialization.UntypedNode;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
@jakarta.annotation.Generated("com.microsoft.kiota")
public class EstimateResponse implements Parsable {
    /**
     * The currency property
     */
    private UntypedNode currency;
    /**
     * Names this estimate, so the change event sent after apply can refer to it. Only in an answer that was kept.
     */
    private String estimateId;
    /**
     * The formatVersion property
     */
    private UntypedNode formatVersion;
    /**
     * One answer per resource sent, those left the same included (an endpoint from before 2026-11-19 left them out).
     */
    private java.util.List<EstimateResourceEstimate> resources;
    /**
     * Whether the endpoint kept the estimate (docs/adr/0140). false when the request said store: false or the company keeps nothing for every run: the answer then has no estimateId and no url, and nothing of the request was written. Left out by an endpoint from before 2026-11-21, which kept every estimate.
     */
    private Boolean stored;
    /**
     * The estimate&apos;s page in the reports (docs/adr/0133). Only in an answer that was kept. The page names the resources from what was kept; a client from before 2026-11-21, which sent no names, added #names=&lt;base64url of a JSON object of key to name&gt;, which the page still reads.
     */
    private String url;
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link EstimateResponse}
     */
    @jakarta.annotation.Nonnull
    public static EstimateResponse createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new EstimateResponse();
    }
    /**
     * Gets the currency property value. The currency property
     * @return a {@link UntypedNode}
     */
    @jakarta.annotation.Nullable
    public UntypedNode getCurrency() {
        return this.currency;
    }
    /**
     * Gets the estimateId property value. Names this estimate, so the change event sent after apply can refer to it. Only in an answer that was kept.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getEstimateId() {
        return this.estimateId;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(6);
        deserializerMap.put("currency", (n) -> { this.setCurrency(n.getObjectValue(UntypedNode::createFromDiscriminatorValue)); });
        deserializerMap.put("estimateId", (n) -> { this.setEstimateId(n.getStringValue()); });
        deserializerMap.put("formatVersion", (n) -> { this.setFormatVersion(n.getObjectValue(UntypedNode::createFromDiscriminatorValue)); });
        deserializerMap.put("resources", (n) -> { this.setResources(n.getCollectionOfObjectValues(EstimateResourceEstimate::createFromDiscriminatorValue)); });
        deserializerMap.put("stored", (n) -> { this.setStored(n.getBooleanValue()); });
        deserializerMap.put("url", (n) -> { this.setUrl(n.getStringValue()); });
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
     * Gets the resources property value. One answer per resource sent, those left the same included (an endpoint from before 2026-11-19 left them out).
     * @return a {@link java.util.List<EstimateResourceEstimate>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<EstimateResourceEstimate> getResources() {
        return this.resources;
    }
    /**
     * Gets the stored property value. Whether the endpoint kept the estimate (docs/adr/0140). false when the request said store: false or the company keeps nothing for every run: the answer then has no estimateId and no url, and nothing of the request was written. Left out by an endpoint from before 2026-11-21, which kept every estimate.
     * @return a {@link Boolean}
     */
    @jakarta.annotation.Nullable
    public Boolean getStored() {
        return this.stored;
    }
    /**
     * Gets the url property value. The estimate&apos;s page in the reports (docs/adr/0133). Only in an answer that was kept. The page names the resources from what was kept; a client from before 2026-11-21, which sent no names, added #names=&lt;base64url of a JSON object of key to name&gt;, which the page still reads.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getUrl() {
        return this.url;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeObjectValue("currency", this.getCurrency());
        writer.writeStringValue("estimateId", this.getEstimateId());
        writer.writeObjectValue("formatVersion", this.getFormatVersion());
        writer.writeCollectionOfObjectValues("resources", this.getResources());
        writer.writeBooleanValue("stored", this.getStored());
        writer.writeStringValue("url", this.getUrl());
    }
    /**
     * Sets the currency property value. The currency property
     * @param value Value to set for the currency property.
     */
    public void setCurrency(@jakarta.annotation.Nullable final UntypedNode value) {
        this.currency = value;
    }
    /**
     * Sets the estimateId property value. Names this estimate, so the change event sent after apply can refer to it. Only in an answer that was kept.
     * @param value Value to set for the estimateId property.
     */
    public void setEstimateId(@jakarta.annotation.Nullable final String value) {
        this.estimateId = value;
    }
    /**
     * Sets the formatVersion property value. The formatVersion property
     * @param value Value to set for the formatVersion property.
     */
    public void setFormatVersion(@jakarta.annotation.Nullable final UntypedNode value) {
        this.formatVersion = value;
    }
    /**
     * Sets the resources property value. One answer per resource sent, those left the same included (an endpoint from before 2026-11-19 left them out).
     * @param value Value to set for the resources property.
     */
    public void setResources(@jakarta.annotation.Nullable final java.util.List<EstimateResourceEstimate> value) {
        this.resources = value;
    }
    /**
     * Sets the stored property value. Whether the endpoint kept the estimate (docs/adr/0140). false when the request said store: false or the company keeps nothing for every run: the answer then has no estimateId and no url, and nothing of the request was written. Left out by an endpoint from before 2026-11-21, which kept every estimate.
     * @param value Value to set for the stored property.
     */
    public void setStored(@jakarta.annotation.Nullable final Boolean value) {
        this.stored = value;
    }
    /**
     * Sets the url property value. The estimate&apos;s page in the reports (docs/adr/0133). Only in an answer that was kept. The page names the resources from what was kept; a client from before 2026-11-21, which sent no names, added #names=&lt;base64url of a JSON object of key to name&gt;, which the page still reads.
     * @param value Value to set for the url property.
     */
    public void setUrl(@jakarta.annotation.Nullable final String value) {
        this.url = value;
    }
}
