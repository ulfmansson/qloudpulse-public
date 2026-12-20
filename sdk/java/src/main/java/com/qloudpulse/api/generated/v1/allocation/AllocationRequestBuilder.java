package com.qloudpulse.api.generated.v1.allocation;

import com.microsoft.kiota.BaseRequestBuilder;
import com.microsoft.kiota.BaseRequestConfiguration;
import com.microsoft.kiota.HttpMethod;
import com.microsoft.kiota.QueryParameters;
import com.microsoft.kiota.RequestAdapter;
import com.microsoft.kiota.RequestInformation;
import com.microsoft.kiota.RequestOption;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParsableFactory;
import com.qloudpulse.api.generated.models.AllocationStatement;
import com.qloudpulse.api.generated.models.Problem;
import com.qloudpulse.api.generated.v1.allocation.daily.DailyRequestBuilder;
import java.util.Collection;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * Builds and executes requests for operations under /v1/allocation
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class AllocationRequestBuilder extends BaseRequestBuilder {
    /**
     * The daily property
     * @return a {@link DailyRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public DailyRequestBuilder daily() {
        return new DailyRequestBuilder(pathParameters, requestAdapter);
    }
    /**
     * Instantiates a new {@link AllocationRequestBuilder} and sets the default values.
     * @param pathParameters Path parameters for the request
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public AllocationRequestBuilder(@jakarta.annotation.Nonnull final HashMap<String, Object> pathParameters, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/allocation{?key*,month*}", pathParameters);
    }
    /**
     * Instantiates a new {@link AllocationRequestBuilder} and sets the default values.
     * @param rawUrl The raw URL to use for the request builder.
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public AllocationRequestBuilder(@jakarta.annotation.Nonnull final String rawUrl, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/allocation{?key*,month*}", rawUrl);
    }
    /**
     * The month&apos;s showback statement for one of your tag keys (docs/adr/0113): each value&apos;s direct cost, its share of each shared cost and its total, and what was left untagged, the same figures as the Allocation page to the cent. `state` says where the month&apos;s bill stands (docs/adr/0120): `open` for this month, `preliminary` until AWS has finalized every day of it, then `closed`. This month&apos;s figures run to its end on the run rate (`projected`), so they change until it ends. Amounts are decimal strings, never rounded, in `currency`.
     * @return a {@link AllocationStatement}
     * @throws Problem When receiving a 400 status code
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 403 status code
     * @throws Problem When receiving a 404 status code
     * @throws Problem When receiving a 422 status code
     * @throws Problem When receiving a 429 status code
     */
    @jakarta.annotation.Nullable
    public AllocationStatement get() {
        return get(null);
    }
    /**
     * The month&apos;s showback statement for one of your tag keys (docs/adr/0113): each value&apos;s direct cost, its share of each shared cost and its total, and what was left untagged, the same figures as the Allocation page to the cent. `state` says where the month&apos;s bill stands (docs/adr/0120): `open` for this month, `preliminary` until AWS has finalized every day of it, then `closed`. This month&apos;s figures run to its end on the run rate (`projected`), so they change until it ends. Amounts are decimal strings, never rounded, in `currency`.
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link AllocationStatement}
     * @throws Problem When receiving a 400 status code
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 403 status code
     * @throws Problem When receiving a 404 status code
     * @throws Problem When receiving a 422 status code
     * @throws Problem When receiving a 429 status code
     */
    @jakarta.annotation.Nullable
    public AllocationStatement get(@jakarta.annotation.Nullable final java.util.function.Consumer<GetRequestConfiguration> requestConfiguration) {
        final RequestInformation requestInfo = toGetRequestInformation(requestConfiguration);
        final HashMap<String, ParsableFactory<? extends Parsable>> errorMapping = new HashMap<String, ParsableFactory<? extends Parsable>>();
        errorMapping.put("400", Problem::createFromDiscriminatorValue);
        errorMapping.put("401", Problem::createFromDiscriminatorValue);
        errorMapping.put("403", Problem::createFromDiscriminatorValue);
        errorMapping.put("404", Problem::createFromDiscriminatorValue);
        errorMapping.put("422", Problem::createFromDiscriminatorValue);
        errorMapping.put("429", Problem::createFromDiscriminatorValue);
        return this.requestAdapter.send(requestInfo, errorMapping, AllocationStatement::createFromDiscriminatorValue);
    }
    /**
     * The month&apos;s showback statement for one of your tag keys (docs/adr/0113): each value&apos;s direct cost, its share of each shared cost and its total, and what was left untagged, the same figures as the Allocation page to the cent. `state` says where the month&apos;s bill stands (docs/adr/0120): `open` for this month, `preliminary` until AWS has finalized every day of it, then `closed`. This month&apos;s figures run to its end on the run rate (`projected`), so they change until it ends. Amounts are decimal strings, never rounded, in `currency`.
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toGetRequestInformation() {
        return toGetRequestInformation(null);
    }
    /**
     * The month&apos;s showback statement for one of your tag keys (docs/adr/0113): each value&apos;s direct cost, its share of each shared cost and its total, and what was left untagged, the same figures as the Allocation page to the cent. `state` says where the month&apos;s bill stands (docs/adr/0120): `open` for this month, `preliminary` until AWS has finalized every day of it, then `closed`. This month&apos;s figures run to its end on the run rate (`projected`), so they change until it ends. Amounts are decimal strings, never rounded, in `currency`.
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toGetRequestInformation(@jakarta.annotation.Nullable final java.util.function.Consumer<GetRequestConfiguration> requestConfiguration) {
        final RequestInformation requestInfo = new RequestInformation(HttpMethod.GET, urlTemplate, pathParameters);
        requestInfo.configure(requestConfiguration, GetRequestConfiguration::new, x -> x.queryParameters);
        requestInfo.headers.tryAdd("Accept", "application/json");
        return requestInfo;
    }
    /**
     * Returns a request builder with the provided arbitrary URL. Using this method means any other path or query parameters are ignored.
     * @param rawUrl The raw URL to use for the request builder.
     * @return a {@link AllocationRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public AllocationRequestBuilder withUrl(@jakarta.annotation.Nonnull final String rawUrl) {
        Objects.requireNonNull(rawUrl);
        return new AllocationRequestBuilder(rawUrl, requestAdapter);
    }
    /**
     * The month&apos;s showback statement for one of your tag keys (docs/adr/0113): each value&apos;s direct cost, its share of each shared cost and its total, and what was left untagged, the same figures as the Allocation page to the cent. `state` says where the month&apos;s bill stands (docs/adr/0120): `open` for this month, `preliminary` until AWS has finalized every day of it, then `closed`. This month&apos;s figures run to its end on the run rate (`projected`), so they change until it ends. Amounts are decimal strings, never rounded, in `currency`.
     */
    @jakarta.annotation.Generated("com.microsoft.kiota")
    public class GetQueryParameters implements QueryParameters {
        /**
         * A tag key from `keys`. Without it, `Team` when your bill has it, else the first key.
         */
        @jakarta.annotation.Nullable
        public String key;
        /**
         * This month or one of the twelve before it, as `2026-11`. Without it, this month.
         */
        @jakarta.annotation.Nullable
        public String month;
        /**
         * Extracts the query parameters into a map for the URI template parsing.
         * @return a {@link Map<String, Object>}
         */
        @jakarta.annotation.Nonnull
        public Map<String, Object> toQueryParameters() {
            final Map<String, Object> allQueryParams = new HashMap();
            allQueryParams.put("key", key);
            allQueryParams.put("month", month);
            return allQueryParams;
        }
    }
    /**
     * Configuration for the request such as headers, query parameters, and middleware options.
     */
    @jakarta.annotation.Generated("com.microsoft.kiota")
    public class GetRequestConfiguration extends BaseRequestConfiguration {
        /**
         * Request query parameters
         */
        @jakarta.annotation.Nullable
        public GetQueryParameters queryParameters = new GetQueryParameters();
    }
}
