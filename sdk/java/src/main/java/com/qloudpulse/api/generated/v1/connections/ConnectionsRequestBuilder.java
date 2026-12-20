package com.qloudpulse.api.generated.v1.connections;

import com.microsoft.kiota.BaseRequestBuilder;
import com.microsoft.kiota.BaseRequestConfiguration;
import com.microsoft.kiota.HttpMethod;
import com.microsoft.kiota.RequestAdapter;
import com.microsoft.kiota.RequestInformation;
import com.microsoft.kiota.RequestOption;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParsableFactory;
import com.qloudpulse.api.generated.models.Problem;
import com.qloudpulse.api.generated.v1.connections.item.WithProviderItemRequestBuilder;
import java.util.Collection;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * Builds and executes requests for operations under /v1/connections
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class ConnectionsRequestBuilder extends BaseRequestBuilder {
    /**
     * Gets an item from the com.qloudpulse.api.generated.v1.connections.item collection
     * @param provider The provider&apos;s key, as `/v1/connections` gives it.
     * @return a {@link WithProviderItemRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public WithProviderItemRequestBuilder byProvider(@jakarta.annotation.Nonnull final String provider) {
        Objects.requireNonNull(provider);
        final HashMap<String, Object> urlTplParams = new HashMap<String, Object>(this.pathParameters);
        urlTplParams.put("provider", provider);
        return new WithProviderItemRequestBuilder(urlTplParams, requestAdapter);
    }
    /**
     * Instantiates a new {@link ConnectionsRequestBuilder} and sets the default values.
     * @param pathParameters Path parameters for the request
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public ConnectionsRequestBuilder(@jakarta.annotation.Nonnull final HashMap<String, Object> pathParameters, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/connections", pathParameters);
    }
    /**
     * Instantiates a new {@link ConnectionsRequestBuilder} and sets the default values.
     * @param rawUrl The raw URL to use for the request builder.
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public ConnectionsRequestBuilder(@jakarta.annotation.Nonnull final String rawUrl, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/connections", rawUrl);
    }
    /**
     * Every connection of your company with how it is doing, as Clouds and services shows it (docs/adr/2026-12-19-a-companys-connections-are-read-through-v1-connections.md): AWS accounts first, then clusters, then the rest, each by name. What a company connected is no secret from its own people, so any key reads it, one narrowed to a group too. Names, account ids and cluster names only: never a key, a role or a token.
     * @return a {@link ConnectionsGetResponse}
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 404 status code
     * @throws Problem When receiving a 429 status code
     * @throws Problem When receiving a 503 status code
     */
    @jakarta.annotation.Nullable
    public ConnectionsGetResponse get() {
        return get(null);
    }
    /**
     * Every connection of your company with how it is doing, as Clouds and services shows it (docs/adr/2026-12-19-a-companys-connections-are-read-through-v1-connections.md): AWS accounts first, then clusters, then the rest, each by name. What a company connected is no secret from its own people, so any key reads it, one narrowed to a group too. Names, account ids and cluster names only: never a key, a role or a token.
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link ConnectionsGetResponse}
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 404 status code
     * @throws Problem When receiving a 429 status code
     * @throws Problem When receiving a 503 status code
     */
    @jakarta.annotation.Nullable
    public ConnectionsGetResponse get(@jakarta.annotation.Nullable final java.util.function.Consumer<GetRequestConfiguration> requestConfiguration) {
        final RequestInformation requestInfo = toGetRequestInformation(requestConfiguration);
        final HashMap<String, ParsableFactory<? extends Parsable>> errorMapping = new HashMap<String, ParsableFactory<? extends Parsable>>();
        errorMapping.put("401", Problem::createFromDiscriminatorValue);
        errorMapping.put("404", Problem::createFromDiscriminatorValue);
        errorMapping.put("429", Problem::createFromDiscriminatorValue);
        errorMapping.put("503", Problem::createFromDiscriminatorValue);
        return this.requestAdapter.send(requestInfo, errorMapping, ConnectionsGetResponse::createFromDiscriminatorValue);
    }
    /**
     * Every connection of your company with how it is doing, as Clouds and services shows it (docs/adr/2026-12-19-a-companys-connections-are-read-through-v1-connections.md): AWS accounts first, then clusters, then the rest, each by name. What a company connected is no secret from its own people, so any key reads it, one narrowed to a group too. Names, account ids and cluster names only: never a key, a role or a token.
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toGetRequestInformation() {
        return toGetRequestInformation(null);
    }
    /**
     * Every connection of your company with how it is doing, as Clouds and services shows it (docs/adr/2026-12-19-a-companys-connections-are-read-through-v1-connections.md): AWS accounts first, then clusters, then the rest, each by name. What a company connected is no secret from its own people, so any key reads it, one narrowed to a group too. Names, account ids and cluster names only: never a key, a role or a token.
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
     * Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
     * @param rawUrl The raw URL to use for the request builder.
     * @return a {@link ConnectionsRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public ConnectionsRequestBuilder withUrl(@jakarta.annotation.Nonnull final String rawUrl) {
        Objects.requireNonNull(rawUrl);
        return new ConnectionsRequestBuilder(rawUrl, requestAdapter);
    }
    /**
     * Configuration for the request such as headers, query parameters, and middleware options.
     */
    @jakarta.annotation.Generated("com.microsoft.kiota")
    public class GetRequestConfiguration extends BaseRequestConfiguration {
    }
}
