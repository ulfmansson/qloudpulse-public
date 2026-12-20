package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
@jakarta.annotation.Generated("com.microsoft.kiota")
public class EstimateResourceChange implements Parsable {
    /**
     * The priced attributes after the change; null for a delete. One neither side&apos;s inputs set comes from the old state&apos;s outputs; for a resource left the same, from its outputs where its inputs leave one out.
     */
    private EstimateResourceChangeAfter after;
    /**
     * The priced attributes before the change, from the old state&apos;s inputs, and its outputs where the inputs leave one out; null for a create.
     */
    private EstimateResourceChangeBefore before;
    /**
     * same: left as it is. Answered too, with the same figure before and after and no notes, so that the client can add up what the stack costs; a changed resource that refers to it is priced with it.
     */
    private EstimateResourceChangeChange change;
    /**
     * r + the first 16 hex digits of the SHA-256 of the resource&apos;s Pulumi URN or, from a plan, of its address in the plan, such as module.db.aws_db_instance.main[0]. The answer names the resource by it.
     */
    private String key;
    /**
     * What the resource is called: from a preview, the name its URN ends with, such as orders-db; from a plan, its address. Kept with the estimate and shown on its page and its stack&apos;s (docs/adr/0140). Left out by a client from before 2026-11-21, and with --no-store.
     */
    private String name;
    /**
     * For each of the catalogue&apos;s references of this type, the key of the resource it names, such as an ECS service&apos;s task definition, or, for an attribute that is a list of resources, their keys in the order of its items, such as the capacity providers of an ECS service&apos;s capacityProviderStrategies (one key for each strategy, in the strategy&apos;s order; an endpoint from before 2026-11-19 takes single keys only).
     */
    private EstimateResourceChangeReferences references;
    /**
     * The AWS region, the first of: the resource&apos;s own region, its provider&apos;s, --region, the stack&apos;s aws:region, AWS_REGION, AWS_DEFAULT_REGION, and the region of the AWS profile in use on the machine the client runs on. Null when none of them names one; such a resource cannot be priced.
     */
    private String region;
    /**
     * The cloud ID of a resource that exists before the change. Sent only with --with-resource-ids.
     */
    private String resourceId;
    /**
     * The Pulumi type token, such as aws:rds/instance:Instance, or, from a plan, the Terraform type, such as aws_db_instance.
     */
    private String type;
    /**
     * Priced attributes whose value after the change is known only after apply, or is a secret. Their values are not sent. From a plan: only those the configuration sets from a value not yet known, or that the plan marks sensitive. An attribute the configuration leaves out and the provider fills in after apply is left out here too, as a preview&apos;s inputs leave it out, so that it is priced by AWS&apos;s default.
     */
    private java.util.List<String> unknown;
    /**
     * The resource&apos;s Pulumi URN, whose SHA-256 the key starts. Kept beside the name (docs/adr/0140). Never from a plan, which has none.
     */
    private String urn;
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link EstimateResourceChange}
     */
    @jakarta.annotation.Nonnull
    public static EstimateResourceChange createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new EstimateResourceChange();
    }
    /**
     * Gets the after property value. The priced attributes after the change; null for a delete. One neither side&apos;s inputs set comes from the old state&apos;s outputs; for a resource left the same, from its outputs where its inputs leave one out.
     * @return a {@link EstimateResourceChangeAfter}
     */
    @jakarta.annotation.Nullable
    public EstimateResourceChangeAfter getAfter() {
        return this.after;
    }
    /**
     * Gets the before property value. The priced attributes before the change, from the old state&apos;s inputs, and its outputs where the inputs leave one out; null for a create.
     * @return a {@link EstimateResourceChangeBefore}
     */
    @jakarta.annotation.Nullable
    public EstimateResourceChangeBefore getBefore() {
        return this.before;
    }
    /**
     * Gets the change property value. same: left as it is. Answered too, with the same figure before and after and no notes, so that the client can add up what the stack costs; a changed resource that refers to it is priced with it.
     * @return a {@link EstimateResourceChangeChange}
     */
    @jakarta.annotation.Nullable
    public EstimateResourceChangeChange getChange() {
        return this.change;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(11);
        deserializerMap.put("after", (n) -> { this.setAfter(n.getObjectValue(EstimateResourceChangeAfter::createFromDiscriminatorValue)); });
        deserializerMap.put("before", (n) -> { this.setBefore(n.getObjectValue(EstimateResourceChangeBefore::createFromDiscriminatorValue)); });
        deserializerMap.put("change", (n) -> { this.setChange(n.getEnumValue(EstimateResourceChangeChange::forValue)); });
        deserializerMap.put("key", (n) -> { this.setKey(n.getStringValue()); });
        deserializerMap.put("name", (n) -> { this.setName(n.getStringValue()); });
        deserializerMap.put("references", (n) -> { this.setReferences(n.getObjectValue(EstimateResourceChangeReferences::createFromDiscriminatorValue)); });
        deserializerMap.put("region", (n) -> { this.setRegion(n.getStringValue()); });
        deserializerMap.put("resourceId", (n) -> { this.setResourceId(n.getStringValue()); });
        deserializerMap.put("type", (n) -> { this.setType(n.getStringValue()); });
        deserializerMap.put("unknown", (n) -> { this.setUnknown(n.getCollectionOfPrimitiveValues(String.class)); });
        deserializerMap.put("urn", (n) -> { this.setUrn(n.getStringValue()); });
        return deserializerMap;
    }
    /**
     * Gets the key property value. r + the first 16 hex digits of the SHA-256 of the resource&apos;s Pulumi URN or, from a plan, of its address in the plan, such as module.db.aws_db_instance.main[0]. The answer names the resource by it.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getKey() {
        return this.key;
    }
    /**
     * Gets the name property value. What the resource is called: from a preview, the name its URN ends with, such as orders-db; from a plan, its address. Kept with the estimate and shown on its page and its stack&apos;s (docs/adr/0140). Left out by a client from before 2026-11-21, and with --no-store.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getName() {
        return this.name;
    }
    /**
     * Gets the references property value. For each of the catalogue&apos;s references of this type, the key of the resource it names, such as an ECS service&apos;s task definition, or, for an attribute that is a list of resources, their keys in the order of its items, such as the capacity providers of an ECS service&apos;s capacityProviderStrategies (one key for each strategy, in the strategy&apos;s order; an endpoint from before 2026-11-19 takes single keys only).
     * @return a {@link EstimateResourceChangeReferences}
     */
    @jakarta.annotation.Nullable
    public EstimateResourceChangeReferences getReferences() {
        return this.references;
    }
    /**
     * Gets the region property value. The AWS region, the first of: the resource&apos;s own region, its provider&apos;s, --region, the stack&apos;s aws:region, AWS_REGION, AWS_DEFAULT_REGION, and the region of the AWS profile in use on the machine the client runs on. Null when none of them names one; such a resource cannot be priced.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getRegion() {
        return this.region;
    }
    /**
     * Gets the resourceId property value. The cloud ID of a resource that exists before the change. Sent only with --with-resource-ids.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getResourceId() {
        return this.resourceId;
    }
    /**
     * Gets the type property value. The Pulumi type token, such as aws:rds/instance:Instance, or, from a plan, the Terraform type, such as aws_db_instance.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getType() {
        return this.type;
    }
    /**
     * Gets the unknown property value. Priced attributes whose value after the change is known only after apply, or is a secret. Their values are not sent. From a plan: only those the configuration sets from a value not yet known, or that the plan marks sensitive. An attribute the configuration leaves out and the provider fills in after apply is left out here too, as a preview&apos;s inputs leave it out, so that it is priced by AWS&apos;s default.
     * @return a {@link java.util.List<String>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<String> getUnknown() {
        return this.unknown;
    }
    /**
     * Gets the urn property value. The resource&apos;s Pulumi URN, whose SHA-256 the key starts. Kept beside the name (docs/adr/0140). Never from a plan, which has none.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getUrn() {
        return this.urn;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeObjectValue("after", this.getAfter());
        writer.writeObjectValue("before", this.getBefore());
        writer.writeEnumValue("change", this.getChange());
        writer.writeStringValue("key", this.getKey());
        writer.writeStringValue("name", this.getName());
        writer.writeObjectValue("references", this.getReferences());
        writer.writeStringValue("region", this.getRegion());
        writer.writeStringValue("resourceId", this.getResourceId());
        writer.writeStringValue("type", this.getType());
        writer.writeCollectionOfPrimitiveValues("unknown", this.getUnknown());
        writer.writeStringValue("urn", this.getUrn());
    }
    /**
     * Sets the after property value. The priced attributes after the change; null for a delete. One neither side&apos;s inputs set comes from the old state&apos;s outputs; for a resource left the same, from its outputs where its inputs leave one out.
     * @param value Value to set for the after property.
     */
    public void setAfter(@jakarta.annotation.Nullable final EstimateResourceChangeAfter value) {
        this.after = value;
    }
    /**
     * Sets the before property value. The priced attributes before the change, from the old state&apos;s inputs, and its outputs where the inputs leave one out; null for a create.
     * @param value Value to set for the before property.
     */
    public void setBefore(@jakarta.annotation.Nullable final EstimateResourceChangeBefore value) {
        this.before = value;
    }
    /**
     * Sets the change property value. same: left as it is. Answered too, with the same figure before and after and no notes, so that the client can add up what the stack costs; a changed resource that refers to it is priced with it.
     * @param value Value to set for the change property.
     */
    public void setChange(@jakarta.annotation.Nullable final EstimateResourceChangeChange value) {
        this.change = value;
    }
    /**
     * Sets the key property value. r + the first 16 hex digits of the SHA-256 of the resource&apos;s Pulumi URN or, from a plan, of its address in the plan, such as module.db.aws_db_instance.main[0]. The answer names the resource by it.
     * @param value Value to set for the key property.
     */
    public void setKey(@jakarta.annotation.Nullable final String value) {
        this.key = value;
    }
    /**
     * Sets the name property value. What the resource is called: from a preview, the name its URN ends with, such as orders-db; from a plan, its address. Kept with the estimate and shown on its page and its stack&apos;s (docs/adr/0140). Left out by a client from before 2026-11-21, and with --no-store.
     * @param value Value to set for the name property.
     */
    public void setName(@jakarta.annotation.Nullable final String value) {
        this.name = value;
    }
    /**
     * Sets the references property value. For each of the catalogue&apos;s references of this type, the key of the resource it names, such as an ECS service&apos;s task definition, or, for an attribute that is a list of resources, their keys in the order of its items, such as the capacity providers of an ECS service&apos;s capacityProviderStrategies (one key for each strategy, in the strategy&apos;s order; an endpoint from before 2026-11-19 takes single keys only).
     * @param value Value to set for the references property.
     */
    public void setReferences(@jakarta.annotation.Nullable final EstimateResourceChangeReferences value) {
        this.references = value;
    }
    /**
     * Sets the region property value. The AWS region, the first of: the resource&apos;s own region, its provider&apos;s, --region, the stack&apos;s aws:region, AWS_REGION, AWS_DEFAULT_REGION, and the region of the AWS profile in use on the machine the client runs on. Null when none of them names one; such a resource cannot be priced.
     * @param value Value to set for the region property.
     */
    public void setRegion(@jakarta.annotation.Nullable final String value) {
        this.region = value;
    }
    /**
     * Sets the resourceId property value. The cloud ID of a resource that exists before the change. Sent only with --with-resource-ids.
     * @param value Value to set for the resourceId property.
     */
    public void setResourceId(@jakarta.annotation.Nullable final String value) {
        this.resourceId = value;
    }
    /**
     * Sets the type property value. The Pulumi type token, such as aws:rds/instance:Instance, or, from a plan, the Terraform type, such as aws_db_instance.
     * @param value Value to set for the type property.
     */
    public void setType(@jakarta.annotation.Nullable final String value) {
        this.type = value;
    }
    /**
     * Sets the unknown property value. Priced attributes whose value after the change is known only after apply, or is a secret. Their values are not sent. From a plan: only those the configuration sets from a value not yet known, or that the plan marks sensitive. An attribute the configuration leaves out and the provider fills in after apply is left out here too, as a preview&apos;s inputs leave it out, so that it is priced by AWS&apos;s default.
     * @param value Value to set for the unknown property.
     */
    public void setUnknown(@jakarta.annotation.Nullable final java.util.List<String> value) {
        this.unknown = value;
    }
    /**
     * Sets the urn property value. The resource&apos;s Pulumi URN, whose SHA-256 the key starts. Kept beside the name (docs/adr/0140). Never from a plan, which has none.
     * @param value Value to set for the urn property.
     */
    public void setUrn(@jakarta.annotation.Nullable final String value) {
        this.urn = value;
    }
}
