using System;
using System.Globalization;
using System.Net.Http;
using System.Threading;
using System.Threading.Tasks;

namespace Qloudpulse.Api
{
    /// <summary>
    /// Retries a 429 after the wait its <c>Retry-After</c> asks for (seconds or an HTTP date; one second when it says
    /// nothing), up to a set number of times, then hands the last 429 on to be thrown as a Problem. A wait longer than
    /// the most it will wait is not waited: that 429 is thrown at once. Nothing but a 429 is retried, so a POST is
    /// never sent twice after the server may have taken it. Kiota's own RetryHandler, which also retries 503 and 504,
    /// is left out of the client.
    /// </summary>
    internal sealed class RateLimitRetryHandler : DelegatingHandler
    {
        private static readonly TimeSpan DefaultWait = TimeSpan.FromSeconds(1);

        private readonly int _maxRetries;
        private readonly TimeSpan _maxWait;
        private readonly Func<TimeSpan, CancellationToken, Task> _delay;

        internal RateLimitRetryHandler(int maxRetries, TimeSpan maxWait, Func<TimeSpan, CancellationToken, Task>? delay = null)
        {
            _maxRetries = maxRetries;
            _maxWait = maxWait;
            _delay = delay ?? Task.Delay;
        }

        protected override async Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken cancellationToken)
        {
            // A body has to be read again for a retry: buffered, it is.
            if (request.Content != null && _maxRetries > 0)
            {
                await request.Content.LoadIntoBufferAsync().ConfigureAwait(false);
            }

            var response = await base.SendAsync(request, cancellationToken).ConfigureAwait(false);
            for (var retry = 0; (int)response.StatusCode == 429 && retry < _maxRetries; retry++)
            {
                var wait = RetryAfter(response, DateTimeOffset.UtcNow);
                if (wait > _maxWait)
                {
                    return response;
                }
                response.Dispose();
                await _delay(wait, cancellationToken).ConfigureAwait(false);
                response = await base.SendAsync(request, cancellationToken).ConfigureAwait(false);
            }
            return response;
        }

        /// <summary>The wait a 429's <c>Retry-After</c> asks for: delay-seconds or an HTTP date, never negative.</summary>
        internal static TimeSpan RetryAfter(HttpResponseMessage response, DateTimeOffset now)
        {
            if (!response.Headers.TryGetValues("Retry-After", out var values))
            {
                return DefaultWait;
            }
            foreach (var raw in values)
            {
                return RetryAfter(raw, now);
            }
            return DefaultWait;
        }

        internal static TimeSpan RetryAfter(string? value, DateTimeOffset now)
        {
            var v = value?.Trim();
            if (string.IsNullOrEmpty(v))
            {
                return DefaultWait;
            }
            if (IsDigits(v!))
            {
                return long.TryParse(v, NumberStyles.None, CultureInfo.InvariantCulture, out var seconds) && seconds <= (long)TimeSpan.MaxValue.TotalSeconds
                    ? TimeSpan.FromSeconds(seconds)
                    : TimeSpan.MaxValue;
            }
            if (DateTimeOffset.TryParseExact(v, "r", CultureInfo.InvariantCulture, DateTimeStyles.AssumeUniversal, out var at))
            {
                var wait = at - now;
                return wait < TimeSpan.Zero ? TimeSpan.Zero : wait;
            }
            return DefaultWait;
        }

        private static bool IsDigits(string s)
        {
            foreach (var c in s)
            {
                if (c < '0' || c > '9')
                {
                    return false;
                }
            }
            return true;
        }
    }
}
