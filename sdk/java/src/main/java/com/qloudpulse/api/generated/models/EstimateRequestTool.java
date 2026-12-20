package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.ValuedEnum;
import java.util.Objects;

/**
 * What the change was read from: `pulumi preview --json`, or a plan as `terraform show -json` or `tofu show -json` writes it. A request read from a plan is in the plan&apos;s names and shape, as the catalogue answered a question with the same tool: each type by its Terraform name, attributes and references in snake_case, and a block as the list the plan writes. The endpoint turns it into the catalogue&apos;s own names before it prices or keeps it.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public enum EstimateRequestTool implements ValuedEnum {
    Pulumi("pulumi"),
    Terraform("terraform"),
    Opentofu("opentofu");
    public final String value;
    EstimateRequestTool(final String value) {
        this.value = value;
    }
    @jakarta.annotation.Nonnull
    public String getValue() { return this.value; }
    @jakarta.annotation.Nullable
    public static EstimateRequestTool forValue(@jakarta.annotation.Nonnull final String searchValue) {
        Objects.requireNonNull(searchValue);
        switch(searchValue) {
            case "pulumi": return Pulumi;
            case "terraform": return Terraform;
            case "opentofu": return Opentofu;
            default: return null;
        }
    }
}
