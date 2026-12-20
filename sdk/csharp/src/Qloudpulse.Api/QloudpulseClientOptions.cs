using System;
using System.Net.Http;
using Microsoft.Extensions.Logging;

namespace Qloudpulse.Api
{
    /// <summary>
    /// What <see cref="QloudpulseClientFactory.Create(string, QloudpulseClientOptions?)"/> makes a client with. Every
    /// property has a default; set only what you need.
    /// </summary>
    public sealed class QloudpulseClientOptions
    {
        /// <summary>
        /// Where the API is: <c>https://api.qloudpulse.com</c> (<see cref="QloudpulseClientFactory.DefaultBaseUrl"/>)
        /// by default, or a self-hosted install. It has to be <c>https</c>; plain <c>http</c> is taken only for
        /// <c>localhost</c> or a loopback address, for tests.
        /// </summary>
        public Uri BaseUrl { get; set; } = QloudpulseClientFactory.DefaultBaseUrl;

        /// <summary>How many times a 429 is retried before it is thrown; 3 by default, 0 to throw the first.</summary>
        public int MaxRetries { get; set; } = 3;

        /// <summary>
        /// The longest <c>Retry-After</c> that is waited out; a 429 asking for longer is thrown at once. Two minutes
        /// by default.
        /// </summary>
        public TimeSpan MaxRetryWait { get; set; } = TimeSpan.FromMinutes(2);

        /// <summary>How long one call may take, retries included; 100 seconds by default.</summary>
        public TimeSpan Timeout { get; set; } = TimeSpan.FromSeconds(100);

        /// <summary>
        /// Where a <c>Deprecation</c> or <c>Sunset</c> header is reported, once per process, as a warning. Without
        /// one it goes to <see cref="System.Diagnostics.Trace"/>.
        /// </summary>
        public ILogger? Logger { get; set; }

        /// <summary>
        /// The handler that sends the requests, such as a <see cref="HttpClientHandler"/> with a proxy. Kiota's own
        /// by default. The client owns it from then on.
        /// </summary>
        public HttpMessageHandler? InnerHandler { get; set; }
    }
}
