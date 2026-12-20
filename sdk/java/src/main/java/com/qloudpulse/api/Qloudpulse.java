package com.qloudpulse.api;

import com.microsoft.kiota.authentication.BaseBearerTokenAuthenticationProvider;
import com.microsoft.kiota.http.KiotaClientFactory;
import com.microsoft.kiota.http.middleware.RetryHandler;
import com.qloudpulse.api.generated.QloudpulseClient;
import java.net.URI;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Objects;
import okhttp3.Interceptor;
import okhttp3.OkHttpClient;

/**
 * Makes a {@link QloudpulseClient} for qloudpulse's public API, {@code /v1}.
 *
 * <pre>{@code
 * QloudpulseClient client = Qloudpulse.builder(System.getenv("QLOUDPULSE_API_KEY")).build();
 * Rows rows = client.v1().reports().byReport("cost").get();
 * }</pre>
 *
 * <p>The client it makes:
 *
 * <ul>
 *   <li>sends the token as a bearer token to the base URL's host and to no other, not even after a redirect;
 *   <li>throws {@link com.qloudpulse.api.generated.models.Problem} for every refusal, whether the contract documents
 *       its status or not; compare its {@code getType()} with {@link ProblemTypes};
 *   <li>waits out a 429 for as long as {@code Retry-After} says, up to {@link Builder#maxRetries(int)} times, then
 *       throws it;
 *   <li>reports a {@code Deprecation} or {@code Sunset} header once per JVM, at {@code WARNING} on the {@code
 *       System.Logger} named {@code com.qloudpulse.api}.
 * </ul>
 */
public final class Qloudpulse {
    /** Where the hosted API is. */
    public static final URI DEFAULT_BASE_URL = URI.create("https://api.qloudpulse.com");

    private Qloudpulse() {}

    /**
     * Starts a client for a token: one of your company's API keys ({@code qpk_}) for the routes that read, or an
     * event source's token ({@code qpev_}) for {@code POST /v1/events} and {@code POST /v1/estimates}.
     *
     * @throws IllegalArgumentException if the token is neither
     */
    public static Builder builder(String token) {
        return new Builder(token);
    }

    /** What a client is made with. */
    public static final class Builder {
        private final String token;
        private URI baseUrl = DEFAULT_BASE_URL;
        private int maxRetries = 3;
        private Duration maxRetryWait = Duration.ofMinutes(2);
        private Duration timeout = Duration.ofSeconds(100);
        private RateLimitRetry.Sleeper sleeper = RateLimitRetry.Sleeper.THREAD;

        private Builder(String token) {
            Objects.requireNonNull(token, "token");
            if (!(token.startsWith("qpk_") || token.startsWith("qpev_")) || token.isBlank()) {
                throw new IllegalArgumentException(
                        "not a qloudpulse token: an API key starts with qpk_ and an event source's token with qpev_");
            }
            this.token = token;
        }

        /**
         * Where the API is, such as {@code https://api.qloudpulse.com} (the default) or a self-hosted install. It has
         * to be {@code https}; plain {@code http} is taken only for a loopback address, for tests.
         */
        public Builder baseUrl(String baseUrl) {
            return baseUrl(URI.create(Objects.requireNonNull(baseUrl, "baseUrl")));
        }

        /** As {@link #baseUrl(String)}. */
        public Builder baseUrl(URI baseUrl) {
            Objects.requireNonNull(baseUrl, "baseUrl");
            String scheme = baseUrl.getScheme() == null ? "" : baseUrl.getScheme().toLowerCase(Locale.ROOT);
            if (baseUrl.getHost() == null || !(scheme.equals("https") || scheme.equals("http"))) {
                throw new IllegalArgumentException("the base URL has to be an absolute https URL: " + baseUrl);
            }
            if (scheme.equals("http") && !TokenProvider.isLoopback(baseUrl.getHost())) {
                throw new IllegalArgumentException(
                        "the base URL has to be https, so that the token is not sent in the clear: " + baseUrl);
            }
            if (baseUrl.getRawQuery() != null || baseUrl.getRawFragment() != null || baseUrl.getRawUserInfo() != null) {
                throw new IllegalArgumentException("the base URL takes no user, query or fragment: " + baseUrl);
            }
            this.baseUrl = baseUrl;
            return this;
        }

        /** How many times a 429 is retried before it is thrown; 3 by default, 0 to throw the first. */
        public Builder maxRetries(int maxRetries) {
            if (maxRetries < 0) {
                throw new IllegalArgumentException("maxRetries cannot be negative");
            }
            this.maxRetries = maxRetries;
            return this;
        }

        /**
         * The longest {@code Retry-After} that is waited out; a 429 asking for longer is thrown at once. Two minutes by
         * default.
         */
        public Builder maxRetryWait(Duration maxRetryWait) {
            Objects.requireNonNull(maxRetryWait, "maxRetryWait");
            if (maxRetryWait.isNegative()) {
                throw new IllegalArgumentException("maxRetryWait cannot be negative");
            }
            this.maxRetryWait = maxRetryWait;
            return this;
        }

        /** How long one call may take, retries included; 100 seconds by default. */
        public Builder timeout(Duration timeout) {
            Objects.requireNonNull(timeout, "timeout");
            if (timeout.isNegative()) {
                throw new IllegalArgumentException("timeout cannot be negative");
            }
            this.timeout = timeout;
            return this;
        }

        /** For the tests: how the retry waits. */
        Builder sleeper(RateLimitRetry.Sleeper sleeper) {
            this.sleeper = Objects.requireNonNull(sleeper, "sleeper");
            return this;
        }

        /** Makes the client. */
        public QloudpulseClient build() {
            String base = baseUrl.toString();
            while (base.endsWith("/")) {
                base = base.substring(0, base.length() - 1);
            }

            // Kiota's own middleware, but for its RetryHandler, which retries 503 and 504 too and would send a POST
            // twice: only a 429 is retried here, by RateLimitRetry.
            List<Interceptor> interceptors = new ArrayList<>();
            for (Interceptor interceptor : KiotaClientFactory.createDefaultInterceptors()) {
                if (interceptor instanceof RetryHandler) {
                    interceptors.add(new ProblemBodies());
                    interceptors.add(new RateLimitRetry(maxRetries, maxRetryWait, sleeper));
                    interceptors.add(new DeprecationNotice());
                } else {
                    interceptors.add(interceptor);
                }
            }
            OkHttpClient http = KiotaClientFactory.create(interceptors)
                    .callTimeout(timeout)
                    .readTimeout(timeout)
                    .build();

            TokenProvider tokens = new TokenProvider(token, baseUrl);
            ProblemRequestAdapter adapter =
                    new ProblemRequestAdapter(new BaseBearerTokenAuthenticationProvider(tokens), http);
            adapter.setBaseUrl(base);
            return new QloudpulseClient(adapter);
        }
    }
}
