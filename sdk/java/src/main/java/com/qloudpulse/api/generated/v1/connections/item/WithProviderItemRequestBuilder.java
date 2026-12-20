package com.qloudpulse.api.generated.v1.connections.item;

import com.microsoft.kiota.BaseRequestBuilder;
import com.microsoft.kiota.RequestAdapter;
import com.qloudpulse.api.generated.v1.connections.item.item.WithRefItemRequestBuilder;
import java.util.HashMap;
import java.util.Objects;
/**
 * Builds and executes requests for operations under /v1/connections/{provider}
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class WithProviderItemRequestBuilder extends BaseRequestBuilder {
    /**
     * Gets an item from the com.qloudpulse.api.generated.v1.connections.item.item collection
     * @param ref The connection&apos;s `ref`, as `/v1/connections` gives it: an AWS account id, a cluster&apos;s name, a connection&apos;s id.
     * @return a {@link WithRefItemRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public WithRefItemRequestBuilder byRef(@jakarta.annotation.Nonnull final String ref) {
        Objects.requireNonNull(ref);
        final HashMap<String, Object> urlTplParams = new HashMap<String, Object>(this.pathParameters);
        urlTplParams.put("ref", ref);
        return new WithRefItemRequestBuilder(urlTplParams, requestAdapter);
    }
    /**
     * Instantiates a new {@link WithProviderItemRequestBuilder} and sets the default values.
     * @param pathParameters Path parameters for the request
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public WithProviderItemRequestBuilder(@jakarta.annotation.Nonnull final HashMap<String, Object> pathParameters, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/connections/{provider}", pathParameters);
    }
    /**
     * Instantiates a new {@link WithProviderItemRequestBuilder} and sets the default values.
     * @param rawUrl The raw URL to use for the request builder.
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public WithProviderItemRequestBuilder(@jakarta.annotation.Nonnull final String rawUrl, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/connections/{provider}", rawUrl);
    }
}
