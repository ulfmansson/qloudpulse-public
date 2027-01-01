package com.qloudpulse.api.generated.v1.allocation.daily;

import com.microsoft.kiota.BaseRequestBuilder;
import com.microsoft.kiota.BaseRequestConfiguration;
import com.microsoft.kiota.HttpMethod;
import com.microsoft.kiota.QueryParameters;
import com.microsoft.kiota.RequestAdapter;
import com.microsoft.kiota.RequestInformation;
import com.microsoft.kiota.RequestOption;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParsableFactory;
import com.qloudpulse.api.generated.models.AllocationDaily;
import com.qloudpulse.api.generated.models.Problem;
import java.time.LocalDate;
import java.util.Collection;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * Builds and executes requests for operations under /v1/allocation/daily
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class DailyRequestBuilder extends BaseRequestBuilder {
    /**
     * Instantiates a new {@link DailyRequestBuilder} and sets the default values.
     * @param pathParameters Path parameters for the request
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public DailyRequestBuilder(@jakarta.annotation.Nonnull final HashMap<String, Object> pathParameters, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/allocation/daily?from={from}&to={to}&value={value}{&cloud*,key*}", pathParameters);
    }
    /**
     * Instantiates a new {@link DailyRequestBuilder} and sets the default values.
     * @param rawUrl The raw URL to use for the request builder.
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public DailyRequestBuilder(@jakarta.annotation.Nonnull final String rawUrl, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/allocation/daily?from={from}&to={to}&value={value}{&cloud*,key*}", rawUrl);
    }
    /**
     * What one value of a tag key cost each day: its direct cost, its share of the key&apos;s shared costs and their sum, for a portal such as Backstage that draws days. A month&apos;s shares are the statement&apos;s (`GET /v1/allocation`), laid over the days the shared cost ran: a day&apos;s share is the value&apos;s fraction of the shared cost&apos;s month times what the shared cost took that day. A value&apos;s days in a month add up to its share in the statement exactly when the window holds the whole month. What rounding leaves over is on the last day of the month the report holds, so a window that ends mid-month can fall a few millionths short. This month&apos;s fractions are the projection&apos;s, so a past day of this month can change until the month ends. Each day the report holds is there, with zeros on a day the value had nothing, and `billStatus` says whether its figures can still change: the last complete day is the last that is not `run-rate`. With `cloud`, a day is `final` only when every one of the clouds asked for says so, `run-rate` when one of them has an estimate for it, and null when one of them does not say.
     * @return a {@link AllocationDaily}
     * @throws Problem When receiving a 400 status code
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 403 status code
     * @throws Problem When receiving a 404 status code
     * @throws Problem When receiving a 422 status code
     * @throws Problem When receiving a 429 status code
     */
    @jakarta.annotation.Nullable
    public AllocationDaily get() {
        return get(null);
    }
    /**
     * What one value of a tag key cost each day: its direct cost, its share of the key&apos;s shared costs and their sum, for a portal such as Backstage that draws days. A month&apos;s shares are the statement&apos;s (`GET /v1/allocation`), laid over the days the shared cost ran: a day&apos;s share is the value&apos;s fraction of the shared cost&apos;s month times what the shared cost took that day. A value&apos;s days in a month add up to its share in the statement exactly when the window holds the whole month. What rounding leaves over is on the last day of the month the report holds, so a window that ends mid-month can fall a few millionths short. This month&apos;s fractions are the projection&apos;s, so a past day of this month can change until the month ends. Each day the report holds is there, with zeros on a day the value had nothing, and `billStatus` says whether its figures can still change: the last complete day is the last that is not `run-rate`. With `cloud`, a day is `final` only when every one of the clouds asked for says so, `run-rate` when one of them has an estimate for it, and null when one of them does not say.
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link AllocationDaily}
     * @throws Problem When receiving a 400 status code
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 403 status code
     * @throws Problem When receiving a 404 status code
     * @throws Problem When receiving a 422 status code
     * @throws Problem When receiving a 429 status code
     */
    @jakarta.annotation.Nullable
    public AllocationDaily get(@jakarta.annotation.Nullable final java.util.function.Consumer<GetRequestConfiguration> requestConfiguration) {
        final RequestInformation requestInfo = toGetRequestInformation(requestConfiguration);
        final HashMap<String, ParsableFactory<? extends Parsable>> errorMapping = new HashMap<String, ParsableFactory<? extends Parsable>>();
        errorMapping.put("400", Problem::createFromDiscriminatorValue);
        errorMapping.put("401", Problem::createFromDiscriminatorValue);
        errorMapping.put("403", Problem::createFromDiscriminatorValue);
        errorMapping.put("404", Problem::createFromDiscriminatorValue);
        errorMapping.put("422", Problem::createFromDiscriminatorValue);
        errorMapping.put("429", Problem::createFromDiscriminatorValue);
        return this.requestAdapter.send(requestInfo, errorMapping, AllocationDaily::createFromDiscriminatorValue);
    }
    /**
     * What one value of a tag key cost each day: its direct cost, its share of the key&apos;s shared costs and their sum, for a portal such as Backstage that draws days. A month&apos;s shares are the statement&apos;s (`GET /v1/allocation`), laid over the days the shared cost ran: a day&apos;s share is the value&apos;s fraction of the shared cost&apos;s month times what the shared cost took that day. A value&apos;s days in a month add up to its share in the statement exactly when the window holds the whole month. What rounding leaves over is on the last day of the month the report holds, so a window that ends mid-month can fall a few millionths short. This month&apos;s fractions are the projection&apos;s, so a past day of this month can change until the month ends. Each day the report holds is there, with zeros on a day the value had nothing, and `billStatus` says whether its figures can still change: the last complete day is the last that is not `run-rate`. With `cloud`, a day is `final` only when every one of the clouds asked for says so, `run-rate` when one of them has an estimate for it, and null when one of them does not say.
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toGetRequestInformation() {
        return toGetRequestInformation(null);
    }
    /**
     * What one value of a tag key cost each day: its direct cost, its share of the key&apos;s shared costs and their sum, for a portal such as Backstage that draws days. A month&apos;s shares are the statement&apos;s (`GET /v1/allocation`), laid over the days the shared cost ran: a day&apos;s share is the value&apos;s fraction of the shared cost&apos;s month times what the shared cost took that day. A value&apos;s days in a month add up to its share in the statement exactly when the window holds the whole month. What rounding leaves over is on the last day of the month the report holds, so a window that ends mid-month can fall a few millionths short. This month&apos;s fractions are the projection&apos;s, so a past day of this month can change until the month ends. Each day the report holds is there, with zeros on a day the value had nothing, and `billStatus` says whether its figures can still change: the last complete day is the last that is not `run-rate`. With `cloud`, a day is `final` only when every one of the clouds asked for says so, `run-rate` when one of them has an estimate for it, and null when one of them does not say.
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
     * @return a {@link DailyRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public DailyRequestBuilder withUrl(@jakarta.annotation.Nonnull final String rawUrl) {
        Objects.requireNonNull(rawUrl);
        return new DailyRequestBuilder(rawUrl, requestAdapter);
    }
    /**
     * What one value of a tag key cost each day: its direct cost, its share of the key&apos;s shared costs and their sum, for a portal such as Backstage that draws days. A month&apos;s shares are the statement&apos;s (`GET /v1/allocation`), laid over the days the shared cost ran: a day&apos;s share is the value&apos;s fraction of the shared cost&apos;s month times what the shared cost took that day. A value&apos;s days in a month add up to its share in the statement exactly when the window holds the whole month. What rounding leaves over is on the last day of the month the report holds, so a window that ends mid-month can fall a few millionths short. This month&apos;s fractions are the projection&apos;s, so a past day of this month can change until the month ends. Each day the report holds is there, with zeros on a day the value had nothing, and `billStatus` says whether its figures can still change: the last complete day is the last that is not `run-rate`. With `cloud`, a day is `final` only when every one of the clouds asked for says so, `run-rate` when one of them has an estimate for it, and null when one of them does not say.
     */
    @jakarta.annotation.Generated("com.microsoft.kiota")
    public class GetQueryParameters implements QueryParameters {
        /**
         * `all` for every cloud&apos;s cost, or one cloud&apos;s key, such as `azure`. Without it, AWS&apos;s alone, as before this parameter was added. A cloud from an uploaded bill that `/v1/connections` has no key for is counted in `all` only. In work: cost from clouds other than AWS is not read here yet. Until it is, `all` gives AWS&apos;s figures alone, and another cloud&apos;s key gives no cost.
         */
        @jakarta.annotation.Nullable
        public String cloud;
        /**
         * The first day, in UTC.
         */
        @jakarta.annotation.Nullable
        public LocalDate from;
        /**
         * A tag key. Without it, `Team` when your bill has it, else the first key.
         */
        @jakarta.annotation.Nullable
        public String key;
        /**
         * The day after the last, in UTC. The window lies within this month and the twelve before it, so it ends at the first day of next month at the latest.
         */
        @jakarta.annotation.Nullable
        public LocalDate to;
        /**
         * One of the key&apos;s values, such as a team&apos;s name, or `(untagged)` for the cost without one. Never empty.
         */
        @jakarta.annotation.Nullable
        public String value;
        /**
         * Extracts the query parameters into a map for the URI template parsing.
         * @return a {@link Map<String, Object>}
         */
        @jakarta.annotation.Nonnull
        public Map<String, Object> toQueryParameters() {
            final Map<String, Object> allQueryParams = new HashMap();
            allQueryParams.put("cloud", cloud);
            allQueryParams.put("from", from);
            allQueryParams.put("key", key);
            allQueryParams.put("to", to);
            allQueryParams.put("value", value);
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
