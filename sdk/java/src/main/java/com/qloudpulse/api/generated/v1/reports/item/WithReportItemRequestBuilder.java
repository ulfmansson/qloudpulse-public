package com.qloudpulse.api.generated.v1.reports.item;

import com.microsoft.kiota.BaseRequestBuilder;
import com.microsoft.kiota.BaseRequestConfiguration;
import com.microsoft.kiota.HttpMethod;
import com.microsoft.kiota.QueryParameters;
import com.microsoft.kiota.RequestAdapter;
import com.microsoft.kiota.RequestInformation;
import com.microsoft.kiota.RequestOption;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParsableFactory;
import com.qloudpulse.api.generated.models.Problem;
import com.qloudpulse.api.generated.models.Rows;
import java.time.OffsetDateTime;
import java.util.Collection;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * Builds and executes requests for operations under /v1/reports/{report}
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class WithReportItemRequestBuilder extends BaseRequestBuilder {
    /**
     * Instantiates a new {@link WithReportItemRequestBuilder} and sets the default values.
     * @param pathParameters Path parameters for the request
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public WithReportItemRequestBuilder(@jakarta.annotation.Nonnull final HashMap<String, Object> pathParameters, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/reports/{report}?from={from}&to={to}{&exclude*,filter*,grain*,groupBy*,level*,limit*}", pathParameters);
    }
    /**
     * Instantiates a new {@link WithReportItemRequestBuilder} and sets the default values.
     * @param rawUrl The raw URL to use for the request builder.
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public WithReportItemRequestBuilder(@jakarta.annotation.Nonnull final String rawUrl, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/reports/{report}?from={from}&to={to}{&exclude*,filter*,grain*,groupBy*,level*,limit*}", rawUrl);
    }
    /**
     * The rows the report page&apos;s CSV download holds, for the window you ask, grouped and filtered as you ask: JSON, or CSV with `Accept: text/csv`. Rows come oldest first, then by their dimensions. A request gives 1,000 rows, or up to 10,000 with `limit`; an answer cut short has `truncated` true (or the `X-Truncated: true` header in CSV). There is no cursor: narrow the window, filter, group by less, or ask for an export. Amounts are decimal strings, never rounded. A key narrowed to one group gets only the rows its group grants, as a member in that group would; a report its group cannot narrow answers 404.
     * @return a {@link Rows}
     * @throws Problem When receiving a 400 status code
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 404 status code
     * @throws Problem When receiving a 409 status code
     * @throws Problem When receiving a 422 status code
     * @throws Problem When receiving a 429 status code
     * @throws Problem When receiving a 503 status code
     */
    @jakarta.annotation.Nullable
    public Rows get() {
        return get(null);
    }
    /**
     * The rows the report page&apos;s CSV download holds, for the window you ask, grouped and filtered as you ask: JSON, or CSV with `Accept: text/csv`. Rows come oldest first, then by their dimensions. A request gives 1,000 rows, or up to 10,000 with `limit`; an answer cut short has `truncated` true (or the `X-Truncated: true` header in CSV). There is no cursor: narrow the window, filter, group by less, or ask for an export. Amounts are decimal strings, never rounded. A key narrowed to one group gets only the rows its group grants, as a member in that group would; a report its group cannot narrow answers 404.
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link Rows}
     * @throws Problem When receiving a 400 status code
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 404 status code
     * @throws Problem When receiving a 409 status code
     * @throws Problem When receiving a 422 status code
     * @throws Problem When receiving a 429 status code
     * @throws Problem When receiving a 503 status code
     */
    @jakarta.annotation.Nullable
    public Rows get(@jakarta.annotation.Nullable final java.util.function.Consumer<GetRequestConfiguration> requestConfiguration) {
        final RequestInformation requestInfo = toGetRequestInformation(requestConfiguration);
        final HashMap<String, ParsableFactory<? extends Parsable>> errorMapping = new HashMap<String, ParsableFactory<? extends Parsable>>();
        errorMapping.put("400", Problem::createFromDiscriminatorValue);
        errorMapping.put("401", Problem::createFromDiscriminatorValue);
        errorMapping.put("404", Problem::createFromDiscriminatorValue);
        errorMapping.put("409", Problem::createFromDiscriminatorValue);
        errorMapping.put("422", Problem::createFromDiscriminatorValue);
        errorMapping.put("429", Problem::createFromDiscriminatorValue);
        errorMapping.put("503", Problem::createFromDiscriminatorValue);
        return this.requestAdapter.send(requestInfo, errorMapping, Rows::createFromDiscriminatorValue);
    }
    /**
     * The rows the report page&apos;s CSV download holds, for the window you ask, grouped and filtered as you ask: JSON, or CSV with `Accept: text/csv`. Rows come oldest first, then by their dimensions. A request gives 1,000 rows, or up to 10,000 with `limit`; an answer cut short has `truncated` true (or the `X-Truncated: true` header in CSV). There is no cursor: narrow the window, filter, group by less, or ask for an export. Amounts are decimal strings, never rounded. A key narrowed to one group gets only the rows its group grants, as a member in that group would; a report its group cannot narrow answers 404.
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toGetRequestInformation() {
        return toGetRequestInformation(null);
    }
    /**
     * The rows the report page&apos;s CSV download holds, for the window you ask, grouped and filtered as you ask: JSON, or CSV with `Accept: text/csv`. Rows come oldest first, then by their dimensions. A request gives 1,000 rows, or up to 10,000 with `limit`; an answer cut short has `truncated` true (or the `X-Truncated: true` header in CSV). There is no cursor: narrow the window, filter, group by less, or ask for an export. Amounts are decimal strings, never rounded. A key narrowed to one group gets only the rows its group grants, as a member in that group would; a report its group cannot narrow answers 404.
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
     * @return a {@link WithReportItemRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public WithReportItemRequestBuilder withUrl(@jakarta.annotation.Nonnull final String rawUrl) {
        Objects.requireNonNull(rawUrl);
        return new WithReportItemRequestBuilder(rawUrl, requestAdapter);
    }
    /**
     * The rows the report page&apos;s CSV download holds, for the window you ask, grouped and filtered as you ask: JSON, or CSV with `Accept: text/csv`. Rows come oldest first, then by their dimensions. A request gives 1,000 rows, or up to 10,000 with `limit`; an answer cut short has `truncated` true (or the `X-Truncated: true` header in CSV). There is no cursor: narrow the window, filter, group by less, or ask for an export. Amounts are decimal strings, never rounded. A key narrowed to one group gets only the rows its group grants, as a member in that group would; a report its group cannot narrow answers 404.
     */
    @jakarta.annotation.Generated("com.microsoft.kiota")
    public class GetQueryParameters implements QueryParameters {
        /**
         * `&lt;column&gt;:&lt;value&gt;`: leave out rows with that value. Repeat for more.
         */
        @jakarta.annotation.Nullable
        public String[] exclude;
        /**
         * `&lt;column&gt;:&lt;value&gt;`: keep only rows with that value. Repeat for more.
         */
        @jakarta.annotation.Nullable
        public String[] filter;
        /**
         * The window&apos;s start, inclusive: ISO 8601 with its offset, such as 2026-11-16T00:00:00Z.
         */
        @jakarta.annotation.Nullable
        public OffsetDateTime from;
        /**
         * How long each row&apos;s bucket is.
         */
        @jakarta.annotation.Nullable
        public GetGrainQueryParameterType grain;
        /**
         * A column to group by, from the report&apos;s `dimensions`. Repeat for more than one: `groupBy=service&amp;groupBy=account_name`. Without it, one row per bucket.
         */
        @jakarta.annotation.Nullable
        public String[] groupBy;
        /**
         * For a savings report: `safe`, `balanced` or `aggressive`. Without it, each environment&apos;s own level.
         */
        @jakarta.annotation.Nullable
        public String level;
        /**
         * The most rows to give, 1 to 10,000.
         */
        @jakarta.annotation.Nullable
        public Integer limit;
        /**
         * The window&apos;s end, exclusive. After `from`.
         */
        @jakarta.annotation.Nullable
        public OffsetDateTime to;
        /**
         * Extracts the query parameters into a map for the URI template parsing.
         * @return a {@link Map<String, Object>}
         */
        @jakarta.annotation.Nonnull
        public Map<String, Object> toQueryParameters() {
            final Map<String, Object> allQueryParams = new HashMap();
            allQueryParams.put("grain", grain);
            allQueryParams.put("from", from);
            allQueryParams.put("level", level);
            allQueryParams.put("limit", limit);
            allQueryParams.put("to", to);
            allQueryParams.put("exclude", exclude);
            allQueryParams.put("filter", filter);
            allQueryParams.put("groupBy", groupBy);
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
