package com.qloudpulse.api.generated.v1.estimates.catalogue;

import com.microsoft.kiota.BaseRequestBuilder;
import com.microsoft.kiota.BaseRequestConfiguration;
import com.microsoft.kiota.HttpMethod;
import com.microsoft.kiota.RequestAdapter;
import com.microsoft.kiota.RequestInformation;
import com.microsoft.kiota.RequestOption;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParsableFactory;
import com.qloudpulse.api.generated.models.EstimateCatalogue;
import com.qloudpulse.api.generated.models.EstimateCatalogueQuestion;
import com.qloudpulse.api.generated.models.Problem;
import java.util.Collection;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * Builds and executes requests for operations under /v1/estimates/catalogue
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class CatalogueRequestBuilder extends BaseRequestBuilder {
    /**
     * Instantiates a new {@link CatalogueRequestBuilder} and sets the default values.
     * @param pathParameters Path parameters for the request
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public CatalogueRequestBuilder(@jakarta.annotation.Nonnull final HashMap<String, Object> pathParameters, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/estimates/catalogue", pathParameters);
    }
    /**
     * Instantiates a new {@link CatalogueRequestBuilder} and sets the default values.
     * @param rawUrl The raw URL to use for the request builder.
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public CatalogueRequestBuilder(@jakarta.annotation.Nonnull final String rawUrl, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/estimates/catalogue", rawUrl);
    }
    /**
     * Name the resource types a preview or a plan found, and get back what the estimates endpoint prices for them and which attributes to send for each. No token: the question holds only type names, and the answer is the same for every company. With `&quot;tool&quot;: &quot;terraform&quot;` or `&quot;opentofu&quot;` the types are a plan&apos;s, such as `aws_db_instance`, and the answer is in a plan&apos;s names. The body is read up to 64 KB and names at most 2,000 types.
     * @param body POST /api/report/public/estimates/catalogue: the resource types the client found in a preview or a plan, type names only. Open without a token.
     * @return a {@link EstimateCatalogue}
     * @throws Problem When receiving a 400 status code
     * @throws Problem When receiving a 413 status code
     */
    @jakarta.annotation.Nullable
    public EstimateCatalogue post(@jakarta.annotation.Nonnull final EstimateCatalogueQuestion body) {
        return post(body, null);
    }
    /**
     * Name the resource types a preview or a plan found, and get back what the estimates endpoint prices for them and which attributes to send for each. No token: the question holds only type names, and the answer is the same for every company. With `&quot;tool&quot;: &quot;terraform&quot;` or `&quot;opentofu&quot;` the types are a plan&apos;s, such as `aws_db_instance`, and the answer is in a plan&apos;s names. The body is read up to 64 KB and names at most 2,000 types.
     * @param body POST /api/report/public/estimates/catalogue: the resource types the client found in a preview or a plan, type names only. Open without a token.
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link EstimateCatalogue}
     * @throws Problem When receiving a 400 status code
     * @throws Problem When receiving a 413 status code
     */
    @jakarta.annotation.Nullable
    public EstimateCatalogue post(@jakarta.annotation.Nonnull final EstimateCatalogueQuestion body, @jakarta.annotation.Nullable final java.util.function.Consumer<PostRequestConfiguration> requestConfiguration) {
        Objects.requireNonNull(body);
        final RequestInformation requestInfo = toPostRequestInformation(body, requestConfiguration);
        final HashMap<String, ParsableFactory<? extends Parsable>> errorMapping = new HashMap<String, ParsableFactory<? extends Parsable>>();
        errorMapping.put("400", Problem::createFromDiscriminatorValue);
        errorMapping.put("413", Problem::createFromDiscriminatorValue);
        return this.requestAdapter.send(requestInfo, errorMapping, EstimateCatalogue::createFromDiscriminatorValue);
    }
    /**
     * Name the resource types a preview or a plan found, and get back what the estimates endpoint prices for them and which attributes to send for each. No token: the question holds only type names, and the answer is the same for every company. With `&quot;tool&quot;: &quot;terraform&quot;` or `&quot;opentofu&quot;` the types are a plan&apos;s, such as `aws_db_instance`, and the answer is in a plan&apos;s names. The body is read up to 64 KB and names at most 2,000 types.
     * @param body POST /api/report/public/estimates/catalogue: the resource types the client found in a preview or a plan, type names only. Open without a token.
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toPostRequestInformation(@jakarta.annotation.Nonnull final EstimateCatalogueQuestion body) {
        return toPostRequestInformation(body, null);
    }
    /**
     * Name the resource types a preview or a plan found, and get back what the estimates endpoint prices for them and which attributes to send for each. No token: the question holds only type names, and the answer is the same for every company. With `&quot;tool&quot;: &quot;terraform&quot;` or `&quot;opentofu&quot;` the types are a plan&apos;s, such as `aws_db_instance`, and the answer is in a plan&apos;s names. The body is read up to 64 KB and names at most 2,000 types.
     * @param body POST /api/report/public/estimates/catalogue: the resource types the client found in a preview or a plan, type names only. Open without a token.
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toPostRequestInformation(@jakarta.annotation.Nonnull final EstimateCatalogueQuestion body, @jakarta.annotation.Nullable final java.util.function.Consumer<PostRequestConfiguration> requestConfiguration) {
        Objects.requireNonNull(body);
        final RequestInformation requestInfo = new RequestInformation(HttpMethod.POST, urlTemplate, pathParameters);
        requestInfo.configure(requestConfiguration, PostRequestConfiguration::new);
        requestInfo.headers.tryAdd("Accept", "application/json");
        requestInfo.setContentFromParsable(requestAdapter, "application/json", body);
        return requestInfo;
    }
    /**
     * Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
     * @param rawUrl The raw URL to use for the request builder.
     * @return a {@link CatalogueRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public CatalogueRequestBuilder withUrl(@jakarta.annotation.Nonnull final String rawUrl) {
        Objects.requireNonNull(rawUrl);
        return new CatalogueRequestBuilder(rawUrl, requestAdapter);
    }
    /**
     * Configuration for the request such as headers, query parameters, and middleware options.
     */
    @jakarta.annotation.Generated("com.microsoft.kiota")
    public class PostRequestConfiguration extends BaseRequestConfiguration {
    }
}
