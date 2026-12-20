package com.qloudpulse.api.generated.v1.connections.item.item;

import com.microsoft.kiota.BaseRequestBuilder;
import com.microsoft.kiota.BaseRequestConfiguration;
import com.microsoft.kiota.HttpMethod;
import com.microsoft.kiota.RequestAdapter;
import com.microsoft.kiota.RequestInformation;
import com.microsoft.kiota.RequestOption;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParsableFactory;
import com.qloudpulse.api.generated.models.ConnectionDetail;
import com.qloudpulse.api.generated.models.Problem;
import java.util.Collection;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * Builds and executes requests for operations under /v1/connections/{provider}/{ref}
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class WithRefItemRequestBuilder extends BaseRequestBuilder {
    /**
     * Instantiates a new {@link WithRefItemRequestBuilder} and sets the default values.
     * @param pathParameters Path parameters for the request
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public WithRefItemRequestBuilder(@jakarta.annotation.Nonnull final HashMap<String, Object> pathParameters, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/connections/{provider}/{ref}", pathParameters);
    }
    /**
     * Instantiates a new {@link WithRefItemRequestBuilder} and sets the default values.
     * @param rawUrl The raw URL to use for the request builder.
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public WithRefItemRequestBuilder(@jakarta.annotation.Nonnull final String rawUrl, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/connections/{provider}/{ref}", rawUrl);
    }
    /**
     * One connection by the `provider` and `ref` that `/v1/connections` gives it, with its setup step by step until its first figure, which a client can poll while someone connects: the connection&apos;s own steps from its health, and the steps of the `qloudpulse-collect` source that feeds the account, where one does. Poll no more than every 5 seconds: the key&apos;s limit is 60 requests a minute. Stop once `done` is true.
     * @return a {@link ConnectionDetail}
     * @throws Problem When receiving a 400 status code
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 404 status code
     * @throws Problem When receiving a 429 status code
     * @throws Problem When receiving a 503 status code
     */
    @jakarta.annotation.Nullable
    public ConnectionDetail get() {
        return get(null);
    }
    /**
     * One connection by the `provider` and `ref` that `/v1/connections` gives it, with its setup step by step until its first figure, which a client can poll while someone connects: the connection&apos;s own steps from its health, and the steps of the `qloudpulse-collect` source that feeds the account, where one does. Poll no more than every 5 seconds: the key&apos;s limit is 60 requests a minute. Stop once `done` is true.
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link ConnectionDetail}
     * @throws Problem When receiving a 400 status code
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 404 status code
     * @throws Problem When receiving a 429 status code
     * @throws Problem When receiving a 503 status code
     */
    @jakarta.annotation.Nullable
    public ConnectionDetail get(@jakarta.annotation.Nullable final java.util.function.Consumer<GetRequestConfiguration> requestConfiguration) {
        final RequestInformation requestInfo = toGetRequestInformation(requestConfiguration);
        final HashMap<String, ParsableFactory<? extends Parsable>> errorMapping = new HashMap<String, ParsableFactory<? extends Parsable>>();
        errorMapping.put("400", Problem::createFromDiscriminatorValue);
        errorMapping.put("401", Problem::createFromDiscriminatorValue);
        errorMapping.put("404", Problem::createFromDiscriminatorValue);
        errorMapping.put("429", Problem::createFromDiscriminatorValue);
        errorMapping.put("503", Problem::createFromDiscriminatorValue);
        return this.requestAdapter.send(requestInfo, errorMapping, ConnectionDetail::createFromDiscriminatorValue);
    }
    /**
     * One connection by the `provider` and `ref` that `/v1/connections` gives it, with its setup step by step until its first figure, which a client can poll while someone connects: the connection&apos;s own steps from its health, and the steps of the `qloudpulse-collect` source that feeds the account, where one does. Poll no more than every 5 seconds: the key&apos;s limit is 60 requests a minute. Stop once `done` is true.
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toGetRequestInformation() {
        return toGetRequestInformation(null);
    }
    /**
     * One connection by the `provider` and `ref` that `/v1/connections` gives it, with its setup step by step until its first figure, which a client can poll while someone connects: the connection&apos;s own steps from its health, and the steps of the `qloudpulse-collect` source that feeds the account, where one does. Poll no more than every 5 seconds: the key&apos;s limit is 60 requests a minute. Stop once `done` is true.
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
     * @return a {@link WithRefItemRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public WithRefItemRequestBuilder withUrl(@jakarta.annotation.Nonnull final String rawUrl) {
        Objects.requireNonNull(rawUrl);
        return new WithRefItemRequestBuilder(rawUrl, requestAdapter);
    }
    /**
     * Configuration for the request such as headers, query parameters, and middleware options.
     */
    @jakarta.annotation.Generated("com.microsoft.kiota")
    public class GetRequestConfiguration extends BaseRequestConfiguration {
    }
}
