package com.qloudpulse.api.generated.v1;

import com.microsoft.kiota.BaseRequestBuilder;
import com.microsoft.kiota.RequestAdapter;
import com.qloudpulse.api.generated.v1.allocation.AllocationRequestBuilder;
import com.qloudpulse.api.generated.v1.connections.ConnectionsRequestBuilder;
import com.qloudpulse.api.generated.v1.costs.CostsRequestBuilder;
import com.qloudpulse.api.generated.v1.estimates.EstimatesRequestBuilder;
import com.qloudpulse.api.generated.v1.events.EventsRequestBuilder;
import com.qloudpulse.api.generated.v1.exports.ExportsRequestBuilder;
import com.qloudpulse.api.generated.v1.openapijson.OpenapiJsonRequestBuilder;
import com.qloudpulse.api.generated.v1.reports.ReportsRequestBuilder;
import java.util.HashMap;
import java.util.Objects;
/**
 * Builds and executes requests for operations under /v1
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class V1RequestBuilder extends BaseRequestBuilder {
    /**
     * The allocation property
     * @return a {@link AllocationRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public AllocationRequestBuilder allocation() {
        return new AllocationRequestBuilder(pathParameters, requestAdapter);
    }
    /**
     * The connections property
     * @return a {@link ConnectionsRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public ConnectionsRequestBuilder connections() {
        return new ConnectionsRequestBuilder(pathParameters, requestAdapter);
    }
    /**
     * The costs property
     * @return a {@link CostsRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public CostsRequestBuilder costs() {
        return new CostsRequestBuilder(pathParameters, requestAdapter);
    }
    /**
     * The estimates property
     * @return a {@link EstimatesRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public EstimatesRequestBuilder estimates() {
        return new EstimatesRequestBuilder(pathParameters, requestAdapter);
    }
    /**
     * The events property
     * @return a {@link EventsRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public EventsRequestBuilder events() {
        return new EventsRequestBuilder(pathParameters, requestAdapter);
    }
    /**
     * The exports property
     * @return a {@link ExportsRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public ExportsRequestBuilder exports() {
        return new ExportsRequestBuilder(pathParameters, requestAdapter);
    }
    /**
     * The openapiJson property
     * @return a {@link OpenapiJsonRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public OpenapiJsonRequestBuilder openapiJson() {
        return new OpenapiJsonRequestBuilder(pathParameters, requestAdapter);
    }
    /**
     * The reports property
     * @return a {@link ReportsRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public ReportsRequestBuilder reports() {
        return new ReportsRequestBuilder(pathParameters, requestAdapter);
    }
    /**
     * Instantiates a new {@link V1RequestBuilder} and sets the default values.
     * @param pathParameters Path parameters for the request
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public V1RequestBuilder(@jakarta.annotation.Nonnull final HashMap<String, Object> pathParameters, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1", pathParameters);
    }
    /**
     * Instantiates a new {@link V1RequestBuilder} and sets the default values.
     * @param rawUrl The raw URL to use for the request builder.
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public V1RequestBuilder(@jakarta.annotation.Nonnull final String rawUrl, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1", rawUrl);
    }
}
