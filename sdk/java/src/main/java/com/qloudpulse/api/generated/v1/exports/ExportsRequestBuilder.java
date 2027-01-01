package com.qloudpulse.api.generated.v1.exports;

import com.microsoft.kiota.BaseRequestBuilder;
import com.microsoft.kiota.BaseRequestConfiguration;
import com.microsoft.kiota.HttpMethod;
import com.microsoft.kiota.RequestAdapter;
import com.microsoft.kiota.RequestInformation;
import com.microsoft.kiota.RequestOption;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParsableFactory;
import com.qloudpulse.api.generated.models.Export;
import com.qloudpulse.api.generated.models.Problem;
import com.qloudpulse.api.generated.v1.exports.item.ExportsItemRequestBuilder;
import java.util.Collection;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
import java.util.UUID;
/**
 * Builds and executes requests for operations under /v1/exports
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class ExportsRequestBuilder extends BaseRequestBuilder {
    /**
     * Gets an item from the com.qloudpulse.api.generated.v1.exports.item collection
     * @param id The export&apos;s `id`, from `POST /v1/exports` or `GET /v1/exports`.
     * @return a {@link ExportsItemRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public ExportsItemRequestBuilder byId(@jakarta.annotation.Nonnull final UUID id) {
        Objects.requireNonNull(id);
        final HashMap<String, Object> urlTplParams = new HashMap<String, Object>(this.pathParameters);
        urlTplParams.put("id", id);
        return new ExportsItemRequestBuilder(urlTplParams, requestAdapter);
    }
    /**
     * Instantiates a new {@link ExportsRequestBuilder} and sets the default values.
     * @param pathParameters Path parameters for the request
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public ExportsRequestBuilder(@jakarta.annotation.Nonnull final HashMap<String, Object> pathParameters, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/exports", pathParameters);
    }
    /**
     * Instantiates a new {@link ExportsRequestBuilder} and sets the default values.
     * @param rawUrl The raw URL to use for the request builder.
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public ExportsRequestBuilder(@jakarta.annotation.Nonnull final String rawUrl, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/exports", rawUrl);
    }
    /**
     * Your company&apos;s last 20 exports, newest first.
     * @return a {@link ExportsGetResponse}
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 403 status code
     * @throws Problem When receiving a 429 status code
     */
    @jakarta.annotation.Nullable
    public ExportsGetResponse get() {
        return get(null);
    }
    /**
     * Your company&apos;s last 20 exports, newest first.
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link ExportsGetResponse}
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 403 status code
     * @throws Problem When receiving a 429 status code
     */
    @jakarta.annotation.Nullable
    public ExportsGetResponse get(@jakarta.annotation.Nullable final java.util.function.Consumer<GetRequestConfiguration> requestConfiguration) {
        final RequestInformation requestInfo = toGetRequestInformation(requestConfiguration);
        final HashMap<String, ParsableFactory<? extends Parsable>> errorMapping = new HashMap<String, ParsableFactory<? extends Parsable>>();
        errorMapping.put("401", Problem::createFromDiscriminatorValue);
        errorMapping.put("403", Problem::createFromDiscriminatorValue);
        errorMapping.put("429", Problem::createFromDiscriminatorValue);
        return this.requestAdapter.send(requestInfo, errorMapping, ExportsGetResponse::createFromDiscriminatorValue);
    }
    /**
     * Builds the file in the background and answers 202 at once; poll `GET /v1/exports/{id}` (the `Location`) until it is `ready`, then download `GET /v1/exports/{id}/file`. `focus` is your bill, every cloud in it, as FOCUS 1.0 at day grain, one gzipped CSV; FOCUS columns qloudpulse does not hold (resource, SKU, quantity, pricing, commitment discount) are empty. `everything` is one zip: every report&apos;s rows by day, the FOCUS bill, change events, budgets, allocation rules, chargeback statements (each with `estimated`, true for one made before its bill was final) and a README. One export at a time per company; whole months, at most 13; a file is kept 7 days and is at most 50 MB compressed, past which the export fails and says to ask for fewer months. An export holds the whole company&apos;s data, so a key narrowed to one group is refused (403) on every export route.
     * @param body The request body
     * @return a {@link Export}
     * @throws Problem When receiving a 400 status code
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 403 status code
     * @throws Problem When receiving a 409 status code
     * @throws Problem When receiving a 429 status code
     */
    @jakarta.annotation.Nullable
    public Export post(@jakarta.annotation.Nonnull final ExportsPostRequestBody body) {
        return post(body, null);
    }
    /**
     * Builds the file in the background and answers 202 at once; poll `GET /v1/exports/{id}` (the `Location`) until it is `ready`, then download `GET /v1/exports/{id}/file`. `focus` is your bill, every cloud in it, as FOCUS 1.0 at day grain, one gzipped CSV; FOCUS columns qloudpulse does not hold (resource, SKU, quantity, pricing, commitment discount) are empty. `everything` is one zip: every report&apos;s rows by day, the FOCUS bill, change events, budgets, allocation rules, chargeback statements (each with `estimated`, true for one made before its bill was final) and a README. One export at a time per company; whole months, at most 13; a file is kept 7 days and is at most 50 MB compressed, past which the export fails and says to ask for fewer months. An export holds the whole company&apos;s data, so a key narrowed to one group is refused (403) on every export route.
     * @param body The request body
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link Export}
     * @throws Problem When receiving a 400 status code
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 403 status code
     * @throws Problem When receiving a 409 status code
     * @throws Problem When receiving a 429 status code
     */
    @jakarta.annotation.Nullable
    public Export post(@jakarta.annotation.Nonnull final ExportsPostRequestBody body, @jakarta.annotation.Nullable final java.util.function.Consumer<PostRequestConfiguration> requestConfiguration) {
        Objects.requireNonNull(body);
        final RequestInformation requestInfo = toPostRequestInformation(body, requestConfiguration);
        final HashMap<String, ParsableFactory<? extends Parsable>> errorMapping = new HashMap<String, ParsableFactory<? extends Parsable>>();
        errorMapping.put("400", Problem::createFromDiscriminatorValue);
        errorMapping.put("401", Problem::createFromDiscriminatorValue);
        errorMapping.put("403", Problem::createFromDiscriminatorValue);
        errorMapping.put("409", Problem::createFromDiscriminatorValue);
        errorMapping.put("429", Problem::createFromDiscriminatorValue);
        return this.requestAdapter.send(requestInfo, errorMapping, Export::createFromDiscriminatorValue);
    }
    /**
     * Your company&apos;s last 20 exports, newest first.
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toGetRequestInformation() {
        return toGetRequestInformation(null);
    }
    /**
     * Your company&apos;s last 20 exports, newest first.
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toGetRequestInformation(@jakarta.annotation.Nullable final java.util.function.Consumer<GetRequestConfiguration> requestConfiguration) {
        final RequestInformation requestInfo = new RequestInformation(HttpMethod.GET, urlTemplate, pathParameters);
        requestInfo.configure(requestConfiguration, GetRequestConfiguration::new);
        requestInfo.headers.tryAdd("Accept", "application/json");
        return requestInfo;
    }
    /**
     * Builds the file in the background and answers 202 at once; poll `GET /v1/exports/{id}` (the `Location`) until it is `ready`, then download `GET /v1/exports/{id}/file`. `focus` is your bill, every cloud in it, as FOCUS 1.0 at day grain, one gzipped CSV; FOCUS columns qloudpulse does not hold (resource, SKU, quantity, pricing, commitment discount) are empty. `everything` is one zip: every report&apos;s rows by day, the FOCUS bill, change events, budgets, allocation rules, chargeback statements (each with `estimated`, true for one made before its bill was final) and a README. One export at a time per company; whole months, at most 13; a file is kept 7 days and is at most 50 MB compressed, past which the export fails and says to ask for fewer months. An export holds the whole company&apos;s data, so a key narrowed to one group is refused (403) on every export route.
     * @param body The request body
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toPostRequestInformation(@jakarta.annotation.Nonnull final ExportsPostRequestBody body) {
        return toPostRequestInformation(body, null);
    }
    /**
     * Builds the file in the background and answers 202 at once; poll `GET /v1/exports/{id}` (the `Location`) until it is `ready`, then download `GET /v1/exports/{id}/file`. `focus` is your bill, every cloud in it, as FOCUS 1.0 at day grain, one gzipped CSV; FOCUS columns qloudpulse does not hold (resource, SKU, quantity, pricing, commitment discount) are empty. `everything` is one zip: every report&apos;s rows by day, the FOCUS bill, change events, budgets, allocation rules, chargeback statements (each with `estimated`, true for one made before its bill was final) and a README. One export at a time per company; whole months, at most 13; a file is kept 7 days and is at most 50 MB compressed, past which the export fails and says to ask for fewer months. An export holds the whole company&apos;s data, so a key narrowed to one group is refused (403) on every export route.
     * @param body The request body
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toPostRequestInformation(@jakarta.annotation.Nonnull final ExportsPostRequestBody body, @jakarta.annotation.Nullable final java.util.function.Consumer<PostRequestConfiguration> requestConfiguration) {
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
     * @return a {@link ExportsRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public ExportsRequestBuilder withUrl(@jakarta.annotation.Nonnull final String rawUrl) {
        Objects.requireNonNull(rawUrl);
        return new ExportsRequestBuilder(rawUrl, requestAdapter);
    }
    /**
     * Configuration for the request such as headers, query parameters, and middleware options.
     */
    @jakarta.annotation.Generated("com.microsoft.kiota")
    public class GetRequestConfiguration extends BaseRequestConfiguration {
    }
    /**
     * Configuration for the request such as headers, query parameters, and middleware options.
     */
    @jakarta.annotation.Generated("com.microsoft.kiota")
    public class PostRequestConfiguration extends BaseRequestConfiguration {
    }
}
