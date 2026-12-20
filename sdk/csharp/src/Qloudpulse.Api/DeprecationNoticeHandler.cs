using System.Collections.Generic;
using System.Linq;
using System.Net.Http;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using Microsoft.Extensions.Logging;

namespace Qloudpulse.Api
{
    /// <summary>
    /// Reports the first <c>Deprecation</c> or <c>Sunset</c> header the API sends, once per process, as a warning on
    /// the client's <see cref="ILogger"/>, or on <see cref="System.Diagnostics.Trace"/> without one: the route a
    /// program calls is going away, and its owner should hear of it before it does.
    /// </summary>
    internal sealed class DeprecationNoticeHandler : DelegatingHandler
    {
        private static int _reported;

        private readonly ILogger? _logger;

        internal DeprecationNoticeHandler(ILogger? logger)
        {
            _logger = logger;
        }

        protected override async Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken cancellationToken)
        {
            var response = await base.SendAsync(request, cancellationToken).ConfigureAwait(false);
            var deprecation = Header(response, "Deprecation");
            var sunset = Header(response, "Sunset");
            if ((deprecation != null || sunset != null) && Interlocked.Exchange(ref _reported, 1) == 0)
            {
                var message = Message(request.Method.Method, request.RequestUri?.AbsolutePath ?? "", deprecation, sunset);
                if (_logger != null)
                {
#pragma warning disable CA2254 // the message is built once, for one warning per process
                    _logger.LogWarning(message);
#pragma warning restore CA2254
                }
                else
                {
                    System.Diagnostics.Trace.TraceWarning(message);
                }
            }
            return response;
        }

        private static string? Header(HttpResponseMessage response, string name)
        {
            IEnumerable<string>? values = null;
            if (!response.Headers.TryGetValues(name, out values) && response.Content != null)
            {
                response.Content.Headers.TryGetValues(name, out values);
            }
            return values?.FirstOrDefault();
        }

        internal static string Message(string method, string path, string? deprecation, string? sunset)
        {
            var m = new StringBuilder("qloudpulse API: ").Append(method).Append(' ').Append(path);
            if (deprecation != null)
            {
                m.Append(" is deprecated (Deprecation: ").Append(deprecation).Append(')');
            }
            else
            {
                m.Append(" is going away");
            }
            if (sunset != null)
            {
                m.Append(" and stops working at ").Append(sunset);
            }
            m.Append(". Update the Qloudpulse.Api package, or see https://qloudpulse.com/api-reference.html.")
                .Append(" Reported once per process.");
            return m.ToString();
        }

        /// <summary>For the tests: report the next one again.</summary>
        internal static void ResetForTests() => Interlocked.Exchange(ref _reported, 0);
    }
}
