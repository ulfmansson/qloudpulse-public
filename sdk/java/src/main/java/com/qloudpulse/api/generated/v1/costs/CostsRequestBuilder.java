package com.qloudpulse.api.generated.v1.costs;

import com.microsoft.kiota.BaseRequestBuilder;
import com.microsoft.kiota.BaseRequestConfiguration;
import com.microsoft.kiota.HttpMethod;
import com.microsoft.kiota.QueryParameters;
import com.microsoft.kiota.RequestAdapter;
import com.microsoft.kiota.RequestInformation;
import com.microsoft.kiota.RequestOption;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParsableFactory;
import com.qloudpulse.api.generated.models.Costs;
import com.qloudpulse.api.generated.models.Problem;
import java.time.LocalDate;
import java.util.Collection;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * Builds and executes requests for operations under /v1/costs
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class CostsRequestBuilder extends BaseRequestBuilder {
    /**
     * Instantiates a new {@link CostsRequestBuilder} and sets the default values.
     * @param pathParameters Path parameters for the request
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public CostsRequestBuilder(@jakarta.annotation.Nonnull final HashMap<String, Object> pathParameters, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/costs?from={from}&to={to}{&exclude*,filter*,grain*,groupBy*,limit*}", pathParameters);
    }
    /**
     * Instantiates a new {@link CostsRequestBuilder} and sets the default values.
     * @param rawUrl The raw URL to use for the request builder.
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public CostsRequestBuilder(@jakarta.annotation.Nonnull final String rawUrl, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/costs?from={from}&to={to}{&exclude*,filter*,grain*,groupBy*,limit*}", rawUrl);
    }
    /**
     * What your clouds billed for a window, by day or by month, grouped by the FOCUS columns you name, every cloud in one answer. It is the bill as it is held, not a view of it: month to date, a share or the week&apos;s biggest rise is your own arithmetic over these rows. A row grouped by `ProviderName` also has `provider`, the catalogue key `/v1/connections` uses, so a client can put a cloud&apos;s cost beside its connection. Each row is in its own `BillingCurrency`, and amounts in different currencies are never added together. `complete` says, for each provider with rows in the window, the last day its bill holds within your filters, whatever the window&apos;s end: a day after it has no figures yet, which is not the same as costing nothing. An empty window is an answer with no rows. A key narrowed to a group reads the rows of the accounts its group grants, matched on `SubAccountId`, and a group that grants no accounts reads no rows; a group that grants by tag is refused, since the bill has no tag column to narrow it by.
     * @return a {@link Costs}
     * @throws Problem When receiving a 400 status code
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 403 status code
     * @throws Problem When receiving a 429 status code
     */
    @jakarta.annotation.Nullable
    public Costs get() {
        return get(null);
    }
    /**
     * What your clouds billed for a window, by day or by month, grouped by the FOCUS columns you name, every cloud in one answer. It is the bill as it is held, not a view of it: month to date, a share or the week&apos;s biggest rise is your own arithmetic over these rows. A row grouped by `ProviderName` also has `provider`, the catalogue key `/v1/connections` uses, so a client can put a cloud&apos;s cost beside its connection. Each row is in its own `BillingCurrency`, and amounts in different currencies are never added together. `complete` says, for each provider with rows in the window, the last day its bill holds within your filters, whatever the window&apos;s end: a day after it has no figures yet, which is not the same as costing nothing. An empty window is an answer with no rows. A key narrowed to a group reads the rows of the accounts its group grants, matched on `SubAccountId`, and a group that grants no accounts reads no rows; a group that grants by tag is refused, since the bill has no tag column to narrow it by.
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link Costs}
     * @throws Problem When receiving a 400 status code
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 403 status code
     * @throws Problem When receiving a 429 status code
     */
    @jakarta.annotation.Nullable
    public Costs get(@jakarta.annotation.Nullable final java.util.function.Consumer<GetRequestConfiguration> requestConfiguration) {
        final RequestInformation requestInfo = toGetRequestInformation(requestConfiguration);
        final HashMap<String, ParsableFactory<? extends Parsable>> errorMapping = new HashMap<String, ParsableFactory<? extends Parsable>>();
        errorMapping.put("400", Problem::createFromDiscriminatorValue);
        errorMapping.put("401", Problem::createFromDiscriminatorValue);
        errorMapping.put("403", Problem::createFromDiscriminatorValue);
        errorMapping.put("429", Problem::createFromDiscriminatorValue);
        return this.requestAdapter.send(requestInfo, errorMapping, Costs::createFromDiscriminatorValue);
    }
    /**
     * What your clouds billed for a window, by day or by month, grouped by the FOCUS columns you name, every cloud in one answer. It is the bill as it is held, not a view of it: month to date, a share or the week&apos;s biggest rise is your own arithmetic over these rows. A row grouped by `ProviderName` also has `provider`, the catalogue key `/v1/connections` uses, so a client can put a cloud&apos;s cost beside its connection. Each row is in its own `BillingCurrency`, and amounts in different currencies are never added together. `complete` says, for each provider with rows in the window, the last day its bill holds within your filters, whatever the window&apos;s end: a day after it has no figures yet, which is not the same as costing nothing. An empty window is an answer with no rows. A key narrowed to a group reads the rows of the accounts its group grants, matched on `SubAccountId`, and a group that grants no accounts reads no rows; a group that grants by tag is refused, since the bill has no tag column to narrow it by.
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toGetRequestInformation() {
        return toGetRequestInformation(null);
    }
    /**
     * What your clouds billed for a window, by day or by month, grouped by the FOCUS columns you name, every cloud in one answer. It is the bill as it is held, not a view of it: month to date, a share or the week&apos;s biggest rise is your own arithmetic over these rows. A row grouped by `ProviderName` also has `provider`, the catalogue key `/v1/connections` uses, so a client can put a cloud&apos;s cost beside its connection. Each row is in its own `BillingCurrency`, and amounts in different currencies are never added together. `complete` says, for each provider with rows in the window, the last day its bill holds within your filters, whatever the window&apos;s end: a day after it has no figures yet, which is not the same as costing nothing. An empty window is an answer with no rows. A key narrowed to a group reads the rows of the accounts its group grants, matched on `SubAccountId`, and a group that grants no accounts reads no rows; a group that grants by tag is refused, since the bill has no tag column to narrow it by.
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
     * @return a {@link CostsRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public CostsRequestBuilder withUrl(@jakarta.annotation.Nonnull final String rawUrl) {
        Objects.requireNonNull(rawUrl);
        return new CostsRequestBuilder(rawUrl, requestAdapter);
    }
    /**
     * What your clouds billed for a window, by day or by month, grouped by the FOCUS columns you name, every cloud in one answer. It is the bill as it is held, not a view of it: month to date, a share or the week&apos;s biggest rise is your own arithmetic over these rows. A row grouped by `ProviderName` also has `provider`, the catalogue key `/v1/connections` uses, so a client can put a cloud&apos;s cost beside its connection. Each row is in its own `BillingCurrency`, and amounts in different currencies are never added together. `complete` says, for each provider with rows in the window, the last day its bill holds within your filters, whatever the window&apos;s end: a day after it has no figures yet, which is not the same as costing nothing. An empty window is an answer with no rows. A key narrowed to a group reads the rows of the accounts its group grants, matched on `SubAccountId`, and a group that grants no accounts reads no rows; a group that grants by tag is refused, since the bill has no tag column to narrow it by.
     */
    @jakarta.annotation.Generated("com.microsoft.kiota")
    public class GetQueryParameters implements QueryParameters {
        /**
         * `column:value`, repeated, as `filter` takes them, `provider:&lt;key&gt;` included: a row with any of them is left out. A value is read whole, commas included.
         */
        @jakarta.annotation.Nullable
        public String[] exclude;
        /**
         * `column:value`, repeated, with a column `groupBy` takes, or `provider` with a catalogue key such as `provider:azure`, which keeps the rows whose `ProviderName` the key stands for: a row is kept when it has one of the values named for each column. An empty value matches a row that has none. A value is read whole, commas included. A key the catalogue does not have keeps no rows.
         */
        @jakarta.annotation.Nullable
        public String[] filter;
        /**
         * The first day, in UTC.
         */
        @jakarta.annotation.Nullable
        public LocalDate from;
        /**
         * One row per day, or per calendar month in UTC. A month&apos;s `period` is `YYYY-MM`.
         */
        @jakarta.annotation.Nullable
        public GetGrainQueryParameterType grain;
        /**
         * The FOCUS columns to group by, repeated or comma-separated, in the order the rows are sorted by. Without it, one row per period and currency. `BillingCurrency` is on every row whether you name it or not.
         */
        @jakarta.annotation.Nonnull
        public GetGroupByQueryParameterType[] groupBy;
        /**
         * The most rows. `truncated` says whether more matched.
         */
        @jakarta.annotation.Nullable
        public Integer limit;
        /**
         * The day after the last, in UTC. At most 13 months after `from`.
         */
        @jakarta.annotation.Nullable
        public LocalDate to;
        /**
         * Extracts the query parameters into a map for the URI template parsing.
         * @return a {@link Map<String, Object>}
         */
        @jakarta.annotation.Nonnull
        public Map<String, Object> toQueryParameters() {
            final Map<String, Object> allQueryParams = new HashMap();
            allQueryParams.put("grain", grain);
            allQueryParams.put("from", from);
            allQueryParams.put("limit", limit);
            allQueryParams.put("to", to);
            allQueryParams.put("groupBy", groupBy);
            allQueryParams.put("exclude", exclude);
            allQueryParams.put("filter", filter);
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
