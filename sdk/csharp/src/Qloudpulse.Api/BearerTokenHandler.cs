using System;
using System.Net;
using System.Net.Http;
using System.Net.Http.Headers;
using System.Threading;
using System.Threading.Tasks;

namespace Qloudpulse.Api
{
    /// <summary>
    /// Puts the token on a request to the base URL's scheme, host and port, and takes any Authorization header off a
    /// request to anywhere else. It is the last handler before the wire, so it sees every hop of a redirect: the
    /// token never follows one to another host, as for an export's file.
    /// </summary>
    internal sealed class BearerTokenHandler : DelegatingHandler
    {
        private readonly string _token;
        private readonly Uri _baseUrl;

        internal BearerTokenHandler(string token, Uri baseUrl)
        {
            _token = token;
            _baseUrl = baseUrl;
        }

        protected override Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken cancellationToken)
        {
            if (IsForBase(request.RequestUri))
            {
                request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", _token);
            }
            else
            {
                request.Headers.Authorization = null;
            }
            return base.SendAsync(request, cancellationToken);
        }

        private bool IsForBase(Uri? uri) =>
            uri != null
            && uri.IsAbsoluteUri
            && string.Equals(uri.Scheme, _baseUrl.Scheme, StringComparison.OrdinalIgnoreCase)
            && string.Equals(uri.Host, _baseUrl.Host, StringComparison.OrdinalIgnoreCase)
            && uri.Port == _baseUrl.Port
            && (uri.Scheme == Uri.UriSchemeHttps || IsLoopback(uri.Host));

        /// <summary>Whether a host is localhost or a literal loopback address; a name is not looked up.</summary>
        internal static bool IsLoopback(string host)
        {
            if (string.Equals(host, "localhost", StringComparison.OrdinalIgnoreCase))
            {
                return true;
            }
            var literal = host.Trim('[', ']');
            return IPAddress.TryParse(literal, out var address) && IPAddress.IsLoopback(address);
        }
    }
}
