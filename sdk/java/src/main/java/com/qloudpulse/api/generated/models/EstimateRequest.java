package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParseNode;
import com.microsoft.kiota.serialization.SerializationWriter;
import com.microsoft.kiota.serialization.UntypedNode;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
@jakarta.annotation.Generated("com.microsoft.kiota")
public class EstimateRequest implements Parsable {
    /**
     * Parts of the answer the client understands. allocations: it shows a figure marked allocatedFrom apart and leaves it out of its totals; without it, such a figure is given in the reason of a not-priced answer.
     */
    private java.util.List<String> features;
    /**
     * Version of this format. Bump only for a change an older reader would read wrongly.
     */
    private UntypedNode formatVersion;
    /**
     * Resource types in the change of the catalogue&apos;s providers but not in its types, with how many of each.
     */
    private java.util.List<EstimateRequestNotPriced> notPriced;
    /**
     * The resources the change creates, updates, replaces or deletes, of the catalogue&apos;s types, and those it leaves the same: every one the preview lists (with --show-sames) or the plan lists (a plan lists every resource), so that the comment can give the whole stack&apos;s cost, or at least those a changed one refers to.
     */
    private java.util.List<EstimateResourceChange> resources;
    /**
     * The project and stack, such as shop/prod, from the resources&apos; URNs (docs/adr/0133), or, for a plan, which names no project or workspace, what the client was told the plan is of. The stacks page lists estimates by it.
     */
    private String stack;
    /**
     * false (qloudpulse-stack estimate --no-store): price the change and keep nothing, no estimate, no page, no point in the stack&apos;s history, and the answer says stored: false (docs/adr/0140). Left out or true: kept, with the names and URNs sent, unless the company keeps nothing for every run. An endpoint from before 2026-11-21 ignores it and keeps the estimate: the answer then carries estimateId and no stored, which a client that sent false must refuse.
     */
    private Boolean store;
    /**
     * What the change was read from: `pulumi preview --json`, or a plan as `terraform show -json` or `tofu show -json` writes it. A request read from a plan is in the plan&apos;s names and shape, as the catalogue answered a question with the same tool: each type by its Terraform name, attributes and references in snake_case, and a block as the list the plan writes. The endpoint turns it into the catalogue&apos;s own names before it prices or keeps it.
     */
    private EstimateRequestTool tool;
    /**
     * Instantiates a new {@link EstimateRequest} and sets the default values.
     */
    public EstimateRequest() {
        this.setStore(true);
    }
    /**
     * Creates a new instance of the appropriate class based on discriminator value
     * @param parseNode The parse node to use to read the discriminator value and create the object
     * @return a {@link EstimateRequest}
     */
    @jakarta.annotation.Nonnull
    public static EstimateRequest createFromDiscriminatorValue(@jakarta.annotation.Nonnull final ParseNode parseNode) {
        Objects.requireNonNull(parseNode);
        return new EstimateRequest();
    }
    /**
     * Gets the features property value. Parts of the answer the client understands. allocations: it shows a figure marked allocatedFrom apart and leaves it out of its totals; without it, such a figure is given in the reason of a not-priced answer.
     * @return a {@link java.util.List<String>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<String> getFeatures() {
        return this.features;
    }
    /**
     * The deserialization information for the current model
     * @return a {@link Map<String, java.util.function.Consumer<ParseNode>>}
     */
    @jakarta.annotation.Nonnull
    public Map<String, java.util.function.Consumer<ParseNode>> getFieldDeserializers() {
        final HashMap<String, java.util.function.Consumer<ParseNode>> deserializerMap = new HashMap<String, java.util.function.Consumer<ParseNode>>(7);
        deserializerMap.put("features", (n) -> { this.setFeatures(n.getCollectionOfPrimitiveValues(String.class)); });
        deserializerMap.put("formatVersion", (n) -> { this.setFormatVersion(n.getObjectValue(UntypedNode::createFromDiscriminatorValue)); });
        deserializerMap.put("notPriced", (n) -> { this.setNotPriced(n.getCollectionOfObjectValues(EstimateRequestNotPriced::createFromDiscriminatorValue)); });
        deserializerMap.put("resources", (n) -> { this.setResources(n.getCollectionOfObjectValues(EstimateResourceChange::createFromDiscriminatorValue)); });
        deserializerMap.put("stack", (n) -> { this.setStack(n.getStringValue()); });
        deserializerMap.put("store", (n) -> { this.setStore(n.getBooleanValue()); });
        deserializerMap.put("tool", (n) -> { this.setTool(n.getEnumValue(EstimateRequestTool::forValue)); });
        return deserializerMap;
    }
    /**
     * Gets the formatVersion property value. Version of this format. Bump only for a change an older reader would read wrongly.
     * @return a {@link UntypedNode}
     */
    @jakarta.annotation.Nullable
    public UntypedNode getFormatVersion() {
        return this.formatVersion;
    }
    /**
     * Gets the notPriced property value. Resource types in the change of the catalogue&apos;s providers but not in its types, with how many of each.
     * @return a {@link java.util.List<EstimateRequestNotPriced>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<EstimateRequestNotPriced> getNotPriced() {
        return this.notPriced;
    }
    /**
     * Gets the resources property value. The resources the change creates, updates, replaces or deletes, of the catalogue&apos;s types, and those it leaves the same: every one the preview lists (with --show-sames) or the plan lists (a plan lists every resource), so that the comment can give the whole stack&apos;s cost, or at least those a changed one refers to.
     * @return a {@link java.util.List<EstimateResourceChange>}
     */
    @jakarta.annotation.Nullable
    public java.util.List<EstimateResourceChange> getResources() {
        return this.resources;
    }
    /**
     * Gets the stack property value. The project and stack, such as shop/prod, from the resources&apos; URNs (docs/adr/0133), or, for a plan, which names no project or workspace, what the client was told the plan is of. The stacks page lists estimates by it.
     * @return a {@link String}
     */
    @jakarta.annotation.Nullable
    public String getStack() {
        return this.stack;
    }
    /**
     * Gets the store property value. false (qloudpulse-stack estimate --no-store): price the change and keep nothing, no estimate, no page, no point in the stack&apos;s history, and the answer says stored: false (docs/adr/0140). Left out or true: kept, with the names and URNs sent, unless the company keeps nothing for every run. An endpoint from before 2026-11-21 ignores it and keeps the estimate: the answer then carries estimateId and no stored, which a client that sent false must refuse.
     * @return a {@link Boolean}
     */
    @jakarta.annotation.Nullable
    public Boolean getStore() {
        return this.store;
    }
    /**
     * Gets the tool property value. What the change was read from: `pulumi preview --json`, or a plan as `terraform show -json` or `tofu show -json` writes it. A request read from a plan is in the plan&apos;s names and shape, as the catalogue answered a question with the same tool: each type by its Terraform name, attributes and references in snake_case, and a block as the list the plan writes. The endpoint turns it into the catalogue&apos;s own names before it prices or keeps it.
     * @return a {@link EstimateRequestTool}
     */
    @jakarta.annotation.Nullable
    public EstimateRequestTool getTool() {
        return this.tool;
    }
    /**
     * Serializes information the current object
     * @param writer Serialization writer to use to serialize this model
     */
    public void serialize(@jakarta.annotation.Nonnull final SerializationWriter writer) {
        Objects.requireNonNull(writer);
        writer.writeCollectionOfPrimitiveValues("features", this.getFeatures());
        writer.writeObjectValue("formatVersion", this.getFormatVersion());
        writer.writeCollectionOfObjectValues("notPriced", this.getNotPriced());
        writer.writeCollectionOfObjectValues("resources", this.getResources());
        writer.writeStringValue("stack", this.getStack());
        writer.writeBooleanValue("store", this.getStore());
        writer.writeEnumValue("tool", this.getTool());
    }
    /**
     * Sets the features property value. Parts of the answer the client understands. allocations: it shows a figure marked allocatedFrom apart and leaves it out of its totals; without it, such a figure is given in the reason of a not-priced answer.
     * @param value Value to set for the features property.
     */
    public void setFeatures(@jakarta.annotation.Nullable final java.util.List<String> value) {
        this.features = value;
    }
    /**
     * Sets the formatVersion property value. Version of this format. Bump only for a change an older reader would read wrongly.
     * @param value Value to set for the formatVersion property.
     */
    public void setFormatVersion(@jakarta.annotation.Nullable final UntypedNode value) {
        this.formatVersion = value;
    }
    /**
     * Sets the notPriced property value. Resource types in the change of the catalogue&apos;s providers but not in its types, with how many of each.
     * @param value Value to set for the notPriced property.
     */
    public void setNotPriced(@jakarta.annotation.Nullable final java.util.List<EstimateRequestNotPriced> value) {
        this.notPriced = value;
    }
    /**
     * Sets the resources property value. The resources the change creates, updates, replaces or deletes, of the catalogue&apos;s types, and those it leaves the same: every one the preview lists (with --show-sames) or the plan lists (a plan lists every resource), so that the comment can give the whole stack&apos;s cost, or at least those a changed one refers to.
     * @param value Value to set for the resources property.
     */
    public void setResources(@jakarta.annotation.Nullable final java.util.List<EstimateResourceChange> value) {
        this.resources = value;
    }
    /**
     * Sets the stack property value. The project and stack, such as shop/prod, from the resources&apos; URNs (docs/adr/0133), or, for a plan, which names no project or workspace, what the client was told the plan is of. The stacks page lists estimates by it.
     * @param value Value to set for the stack property.
     */
    public void setStack(@jakarta.annotation.Nullable final String value) {
        this.stack = value;
    }
    /**
     * Sets the store property value. false (qloudpulse-stack estimate --no-store): price the change and keep nothing, no estimate, no page, no point in the stack&apos;s history, and the answer says stored: false (docs/adr/0140). Left out or true: kept, with the names and URNs sent, unless the company keeps nothing for every run. An endpoint from before 2026-11-21 ignores it and keeps the estimate: the answer then carries estimateId and no stored, which a client that sent false must refuse.
     * @param value Value to set for the store property.
     */
    public void setStore(@jakarta.annotation.Nullable final Boolean value) {
        this.store = value;
    }
    /**
     * Sets the tool property value. What the change was read from: `pulumi preview --json`, or a plan as `terraform show -json` or `tofu show -json` writes it. A request read from a plan is in the plan&apos;s names and shape, as the catalogue answered a question with the same tool: each type by its Terraform name, attributes and references in snake_case, and a block as the list the plan writes. The endpoint turns it into the catalogue&apos;s own names before it prices or keeps it.
     * @param value Value to set for the tool property.
     */
    public void setTool(@jakarta.annotation.Nullable final EstimateRequestTool value) {
        this.tool = value;
    }
}
