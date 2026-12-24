package com.qloudpulse.api.generated.v1.reports;

import com.microsoft.kiota.BaseRequestBuilder;
import com.microsoft.kiota.BaseRequestConfiguration;
import com.microsoft.kiota.HttpMethod;
import com.microsoft.kiota.RequestAdapter;
import com.microsoft.kiota.RequestInformation;
import com.microsoft.kiota.RequestOption;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParsableFactory;
import com.qloudpulse.api.generated.models.Problem;
import com.qloudpulse.api.generated.v1.reports.item.WithReportItemRequestBuilder;
import java.util.Collection;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
/**
 * Builds and executes requests for operations under /v1/reports
 */
@jakarta.annotation.Generated("com.microsoft.kiota")
public class ReportsRequestBuilder extends BaseRequestBuilder {
    /**
     * Gets an item from the com.qloudpulse.api.generated.v1.reports.item collection
     * @param report A report&apos;s `id`, from `GET /v1/reports`.
     * @return a {@link WithReportItemRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public WithReportItemRequestBuilder byReport(@jakarta.annotation.Nonnull final String report) {
        Objects.requireNonNull(report);
        final HashMap<String, Object> urlTplParams = new HashMap<String, Object>(this.pathParameters);
        urlTplParams.put("report", report);
        return new WithReportItemRequestBuilder(urlTplParams, requestAdapter);
    }
    /**
     * Instantiates a new {@link ReportsRequestBuilder} and sets the default values.
     * @param pathParameters Path parameters for the request
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public ReportsRequestBuilder(@jakarta.annotation.Nonnull final HashMap<String, Object> pathParameters, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/reports", pathParameters);
    }
    /**
     * Instantiates a new {@link ReportsRequestBuilder} and sets the default values.
     * @param rawUrl The raw URL to use for the request builder.
     * @param requestAdapter The request adapter to use to execute the requests.
     */
    public ReportsRequestBuilder(@jakarta.annotation.Nonnull final String rawUrl, @jakarta.annotation.Nonnull final RequestAdapter requestAdapter) {
        super(requestAdapter, "{+baseurl}/v1/reports", rawUrl);
    }
    /**
     * Every report your company can read, as the app lists them, with what each can be grouped by and what it holds. A key that reads everything lists every report; a key narrowed to one group lists only those its group&apos;s grants can narrow, as a member in that group sees them. Use a report&apos;s `id` with `GET /v1/reports/{report}`.
     * @return a {@link ReportsGetResponse}
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 429 status code
     */
    @jakarta.annotation.Nullable
    public ReportsGetResponse get() {
        return get(null);
    }
    /**
     * Every report your company can read, as the app lists them, with what each can be grouped by and what it holds. A key that reads everything lists every report; a key narrowed to one group lists only those its group&apos;s grants can narrow, as a member in that group sees them. Use a report&apos;s `id` with `GET /v1/reports/{report}`.
     * @param requestConfiguration Configuration for the request such as headers, query parameters, and middleware options.
     * @return a {@link ReportsGetResponse}
     * @throws Problem When receiving a 401 status code
     * @throws Problem When receiving a 429 status code
     */
    @jakarta.annotation.Nullable
    public ReportsGetResponse get(@jakarta.annotation.Nullable final java.util.function.Consumer<GetRequestConfiguration> requestConfiguration) {
        final RequestInformation requestInfo = toGetRequestInformation(requestConfiguration);
        final HashMap<String, ParsableFactory<? extends Parsable>> errorMapping = new HashMap<String, ParsableFactory<? extends Parsable>>();
        errorMapping.put("401", Problem::createFromDiscriminatorValue);
        errorMapping.put("429", Problem::createFromDiscriminatorValue);
        return this.requestAdapter.send(requestInfo, errorMapping, ReportsGetResponse::createFromDiscriminatorValue);
    }
    /**
     * Every report your company can read, as the app lists them, with what each can be grouped by and what it holds. A key that reads everything lists every report; a key narrowed to one group lists only those its group&apos;s grants can narrow, as a member in that group sees them. Use a report&apos;s `id` with `GET /v1/reports/{report}`.
     * @return a {@link RequestInformation}
     */
    @jakarta.annotation.Nonnull
    public RequestInformation toGetRequestInformation() {
        return toGetRequestInformation(null);
    }
    /**
     * Every report your company can read, as the app lists them, with what each can be grouped by and what it holds. A key that reads everything lists every report; a key narrowed to one group lists only those its group&apos;s grants can narrow, as a member in that group sees them. Use a report&apos;s `id` with `GET /v1/reports/{report}`.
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
     * @return a {@link ReportsRequestBuilder}
     */
    @jakarta.annotation.Nonnull
    public ReportsRequestBuilder withUrl(@jakarta.annotation.Nonnull final String rawUrl) {
        Objects.requireNonNull(rawUrl);
        return new ReportsRequestBuilder(rawUrl, requestAdapter);
    }
    /**
     * Configuration for the request such as headers, query parameters, and middleware options.
     */
    @jakarta.annotation.Generated("com.microsoft.kiota")
    public class GetRequestConfiguration extends BaseRequestConfiguration {
    }
}
