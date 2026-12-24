package com.qloudpulse.api.generated.models;

import com.microsoft.kiota.serialization.ValuedEnum;
import java.util.Objects;

/**
 * What the types were read from; pulumi when left out. With terraform or opentofu the types are a plan&apos;s, such as aws_db_instance, and the answer is in a plan&apos;s names: each type, and its attributes and references in snake_case.
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public enum EstimateCatalogueQuestionTool implements ValuedEnum {
    Pulumi("pulumi"),
    Terraform("terraform"),
    Opentofu("opentofu");
    public final String value;
    EstimateCatalogueQuestionTool(final String value) {
        this.value = value;
    }
    @jakarta.annotation.Nonnull
    public String getValue() { return this.value; }
    @jakarta.annotation.Nullable
    public static EstimateCatalogueQuestionTool forValue(@jakarta.annotation.Nonnull final String searchValue) {
        Objects.requireNonNull(searchValue);
        switch(searchValue) {
            case "pulumi": return Pulumi;
            case "terraform": return Terraform;
            case "opentofu": return Opentofu;
            default: return null;
        }
    }
}
