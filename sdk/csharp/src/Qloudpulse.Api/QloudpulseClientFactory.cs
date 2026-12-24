using System;
using System.Collections.Generic;
using System.Net.Http;
using System.Threading;
using System.Threading.Tasks;
using Microsoft.Kiota.Abstractions.Authentication;
using Microsoft.Kiota.Bundle;
using Microsoft.Kiota.Http.HttpClientLibrary;
using Microsoft.Kiota.Http.HttpClientLibrary.Middleware;
using Qloudpulse.Api.Generated;

namespace Qloudpulse.Api
{
    /// <summary>
    /// Makes a <see cref="QloudpulseClient"/> for qloudpulse's public API, <c>/v1</c>.
    /// </summary>
    /// <example>
    /// <code>
    /// var client = QloudpulseClientFactory.Create(Environment.GetEnvironmentVariable("QLOUDPULSE_API_KEY")!);
    /// var rows = await client.V1.Reports["cost"].GetAsync();
    /// </code>
    /// </example>
    /// <remarks>
    /// The client it makes:
    /// <list type="bullet">
    /// <item>sends the token as a bearer token to the base URL's host and to no other, not even after a redirect;</item>
    /// <item>throws <see cref="Generated.Models.Problem"/> for every refusal, whether the contract documents its status
    /// or not (but <c>POST /v1/events</c>' own 400, which the contract gives the events it refused); compare its
    /// <c>Type</c> with <see cref="ProblemTypes"/>;</item>
    /// <item>waits out a 429 for as long as <c>Retry-After</c> says, up to
    /// <see cref="QloudpulseClientOptions.MaxRetries"/> times, then throws it;</item>
    /// <item>reports a <c>Deprecation</c> or <c>Sunset</c> header once per process, on
    /// <see cref="QloudpulseClientOptions.Logger"/> or else <see cref="System.Diagnostics.Trace"/>.</item>
    /// </list>
    /// </remarks>
    public static class QloudpulseClientFactory
    {
        /// <summary>Where the hosted API is.</summary>
        public static readonly Uri DefaultBaseUrl = new Uri("https://api.qloudpulse.com");

        /// <summary>
        /// Makes a client for a token: one of your company's API keys (<c>qpk_</c>) for the routes that read, or an
        /// event source's token (<c>qpev_</c>) for <c>POST /v1/events</c> and <c>POST /v1/estimates</c>.
        /// </summary>
        /// <exception cref="ArgumentException">The token is neither, or the base URL is not https.</exception>
        public static QloudpulseClient Create(string token, QloudpulseClientOptions? options = null) =>
            Create(token, options ?? new QloudpulseClientOptions(), delay: null);

        /// <summary>As <see cref="Create(string, QloudpulseClientOptions?)"/>, with the retry's wait replaceable for the tests.</summary>
        internal static QloudpulseClient Create(string token, QloudpulseClientOptions options, Func<TimeSpan, CancellationToken, Task>? delay)
        {
            CheckToken(token);
            var baseUrl = CheckBaseUrl(options.BaseUrl);
            if (options.MaxRetries < 0)
            {
                throw new ArgumentOutOfRangeException(nameof(options), "MaxRetries cannot be negative");
            }
            if (options.MaxRetryWait < TimeSpan.Zero)
            {
                throw new ArgumentOutOfRangeException(nameof(options), "MaxRetryWait cannot be negative");
            }

            // Kiota's own middleware, but for its RetryHandler, which retries 503 and 504 too and would send a POST
            // twice: only a 429 is retried here.
            var handlers = new List<DelegatingHandler>();
            foreach (var handler in KiotaClientFactory.CreateDefaultHandlers())
            {
                if (handler is RetryHandler)
                {
                    handlers.Add(new ProblemBodyHandler());
                    handlers.Add(new RateLimitRetryHandler(options.MaxRetries, options.MaxRetryWait, delay));
                    handlers.Add(new DeprecationNoticeHandler(options.Logger));
                }
                else
                {
                    handlers.Add(handler);
                }
            }
            // Last before the wire, so that it sees every hop of a redirect.
            handlers.Add(new BearerTokenHandler(token, baseUrl));

            var http = KiotaClientFactory.Create(handlers, options.InnerHandler ?? KiotaClientFactory.GetDefaultHttpMessageHandler());
            http.Timeout = options.Timeout;

            var adapter = new DefaultRequestAdapter(new AnonymousAuthenticationProvider(), httpClient: http)
            {
                BaseUrl = baseUrl.GetLeftPart(UriPartial.Path).TrimEnd('/'),
            };
            return new QloudpulseClient(new ProblemRequestAdapter(adapter));
        }

        private static void CheckToken(string token)
        {
            if (token == null)
            {
                throw new ArgumentNullException(nameof(token));
            }
            var prefix = token.StartsWith("qpk_", StringComparison.Ordinal) ? 4 : token.StartsWith("qpev_", StringComparison.Ordinal) ? 5 : 0;
            if (prefix == 0 || token.Length == prefix)
            {
                throw new ArgumentException("not a qloudpulse token: an API key starts with qpk_ and an event source's token with qpev_", nameof(token));
            }
            foreach (var c in token)
            {
                if (c <= ' ' || c > '~')
                {
                    throw new ArgumentException("a qloudpulse token has no spaces or control characters", nameof(token));
                }
            }
        }

        private static Uri CheckBaseUrl(Uri? baseUrl)
        {
            if (baseUrl == null)
            {
                throw new ArgumentNullException(nameof(baseUrl));
            }
            if (!baseUrl.IsAbsoluteUri || (baseUrl.Scheme != Uri.UriSchemeHttps && baseUrl.Scheme != Uri.UriSchemeHttp))
            {
                throw new ArgumentException("the base URL has to be an absolute https URL: " + baseUrl, nameof(baseUrl));
            }
            if (baseUrl.Scheme == Uri.UriSchemeHttp && !BearerTokenHandler.IsLoopback(baseUrl.Host))
            {
                throw new ArgumentException("the base URL has to be https, so that the token is not sent in the clear: " + baseUrl, nameof(baseUrl));
            }
            if (baseUrl.UserInfo.Length > 0 || baseUrl.Query.Length > 0 || baseUrl.Fragment.Length > 0)
            {
                throw new ArgumentException("the base URL takes no user, query or fragment: " + baseUrl, nameof(baseUrl));
            }
            return baseUrl;
        }
    }
}
