package com.qloudpulse.api.generated.v1.estimates;

import com.microsoft.kiota.BaseRequestBuilder;
import com.microsoft.kiota.BaseRequestConfiguration;
import com.microsoft.kiota.HttpMethod;
import com.microsoft.kiota.RequestAdapter;
import com.microsoft.kiota.RequestInformation;
import com.microsoft.kiota.RequestOption;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParsableFactory;
import com.qloudpulse.api.generated.models.EstimateRequest;
import com.qloudpulse.api.generated.models.EstimateResponse;
import com.qloudpulse.api.generated.models.Problem;
import com.qloudpulse.api.generated.v1.estimates.catalogue.CatalogueRequestBuilder;
import java.util.Collection;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * Builds and executes requests for operations under /v1/estimates
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class EstimatesRequestBuilder extends BaseRequestBuilder {
    /**
     * The catalogue property
     * @return a {@link CatalogueRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public CatalogueRequestBuilder catalogue() {
        return new CatalogueRequestBuilder(pathParameters, requestAdapter);
    }
    /**
     * Instantiates a new {@link EstimatesRequestBuilder} and sets the default values.
     * @param pathParameters Path parameters for the request
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public EstimatesRequestBuilder(@jakarta.annotation.Nonnull final HashMap<String, Object> pathParameters, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/estimates", pathParameters);
    }
    /**
     * Instantiates a new {@link EstimatesRequestBuilder} and sets the default values.
     * @param rawUrl The raw URL to use for the request builder.
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public EstimatesRequestBuilder(@jakarta.annotation.Nonnull final String rawUrl, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/estimates", rawUrl);
    }
    /**
     * What `qloudpulse-stack estimate` sends from a pipeline (docs/adr/0123): the resources a Pulumi preview or a Terraform or OpenTofu plan changes, with the attributes that set their price, and back comes each one&apos;s monthly cost before and after. The request is an `EstimateRequest` and the answer an `EstimateResponse`, the same `qloudpulse-stack` sends and reads. Ask `POST /v1/estimates/catalogue` first for which attributes to send. A `qloudpulse-stack` client older than the version the install expects, by its `User-Agent`, is refused with a 400 that says which version to get. The body is read up to 1 MB, and a source may ask for 60 estimates a minute.
     * @param body The request body
     * @return a {@link EstimateResponse}
     * @throws Problem When receiving a 400 status code
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 413 status code
     * @throws Problem When receiving a 429 status code
     */
    @jakarta.annotation.Nullable
    public EstimateResponse post(@jakarta.annotation.Nonnull final EstimateRequest body) {
        return post(body, null);
    }
    /**
     * What `qloudpulse-stack estimate` sends from a pipeline (docs/adr/0123): the resources a Pulumi preview or a Terraform or OpenTofu plan changes, with the attributes that set their price, and back comes each one&apos;s monthly cost before and after. The request is an `EstimateRequest` and the answer an `EstimateResponse`, the same `qloudpulse-stack` sends and reads. Ask `POST /v1/estimates/catalogue` first for which attributes to send. A `qloudpulse-stack` client older than the version the install expects, by its `User-Agent`, is refused with a 400 that says which version to get. The body is read up to 1 MB, and a source may ask for 60 estimates a minute.
     * @param body The request body
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link EstimateResponse}
     * @throws Problem When receiving a 400 status code
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 413 status code
     * @throws Problem When receiving a 429 status code
     */
    @jakarta.annotation.Nullable
    public EstimateResponse post(@jakarta.annotation.Nonnull final EstimateRequest body, @jakarta.annotation.Nullable final java.util.function.Consumer<PostRequestConfiguration> requestConfiguration) {
        Objects.requireNonNull(body);
        final RequestInformation requestInfo = toPostRequestInformation(body, requestConfiguration);
        final HashMap<String, ParsableFactory<? extends Parsable>> errorMapping = new HashMap<String, ParsableFactory<? extends Parsable>>();
        errorMapping.put("400", Problem::createFromDiscriminatorValue);
        errorMapping.put("401", Problem::createFromDiscriminatorValue);
        errorMapping.put("413", Problem::createFromDiscriminatorValue);
        errorMapping.put("429", Problem::createFromDiscriminatorValue);
        return this.requestAdapter.send(requestInfo, errorMapping, EstimateResponse::createFromDiscriminatorValue);
    }
    /**
     * What `qloudpulse-stack estimate` sends from a pipeline (docs/adr/0123): the resources a Pulumi preview or a Terraform or OpenTofu plan changes, with the attributes that set their price, and back comes each one&apos;s monthly cost before and after. The request is an `EstimateRequest` and the answer an `EstimateResponse`, the same `qloudpulse-stack` sends and reads. Ask `POST /v1/estimates/catalogue` first for which attributes to send. A `qloudpulse-stack` client older than the version the install expects, by its `User-Agent`, is refused with a 400 that says which version to get. The body is read up to 1 MB, and a source may ask for 60 estimates a minute.
     * @param body The request body
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toPostRequestInformation(@jakarta.annotation.Nonnull final EstimateRequest body) {
        return toPostRequestInformation(body, null);
    }
    /**
     * What `qloudpulse-stack estimate` sends from a pipeline (docs/adr/0123): the resources a Pulumi preview or a Terraform or OpenTofu plan changes, with the attributes that set their price, and back comes each one&apos;s monthly cost before and after. The request is an `EstimateRequest` and the answer an `EstimateResponse`, the same `qloudpulse-stack` sends and reads. Ask `POST /v1/estimates/catalogue` first for which attributes to send. A `qloudpulse-stack` client older than the version the install expects, by its `User-Agent`, is refused with a 400 that says which version to get. The body is read up to 1 MB, and a source may ask for 60 estimates a minute.
     * @param body The request body
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toPostRequestInformation(@jakarta.annotation.Nonnull final EstimateRequest body, @jakarta.annotation.Nullable final java.util.function.Consumer<PostRequestConfiguration> requestConfiguration) {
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
     * @return a {@link EstimatesRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public EstimatesRequestBuilder withUrl(@jakarta.annotation.Nonnull final String rawUrl) {
        Objects.requireNonNull(rawUrl);
        return new EstimatesRequestBuilder(rawUrl, requestAdapter);
    }
    /**
     * Configuration for the request such as headers, query parameters, and middleware options.
     */
    @jakarta.annotation.Generated("com.microsoft.kiota")
    public class PostRequestConfiguration extends BaseRequestConfiguration {
    }
}
