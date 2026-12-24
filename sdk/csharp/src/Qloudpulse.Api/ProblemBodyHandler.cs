using System.Net.Http;
using System.Net.Http.Headers;
using System.Text;
using System.Text.Json;
using System.Threading;
using System.Threading.Tasks;

namespace Qloudpulse.Api
{
    /// <summary>
    /// Gives a refusal that has no JSON body (a proxy's HTML page, an empty 502, a storage error in XML) a problem body
    /// of its own: <c>about:blank</c>, with the status, the reason phrase as <c>title</c> and the start of what was
    /// sent as <c>detail</c>, so that it is read as a <see cref="Generated.Models.Problem"/> like any other.
    /// </summary>
    internal sealed class ProblemBodyHandler : DelegatingHandler
    {
        private const int DetailLimit = 500;

        protected override async Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken cancellationToken)
        {
            var response = await base.SendAsync(request, cancellationToken).ConfigureAwait(false);
            if ((int)response.StatusCode < 400 || IsJson(response.Content?.Headers.ContentType))
            {
                return response;
            }

            var detail = response.Content == null ? string.Empty : await response.Content.ReadAsStringAsync().ConfigureAwait(false);
            detail = detail.Trim();
            if (detail.Length > DetailLimit)
            {
                detail = detail.Substring(0, DetailLimit) + "…";
            }
            var status = (int)response.StatusCode;
            var title = string.IsNullOrWhiteSpace(response.ReasonPhrase) ? "HTTP " + status : response.ReasonPhrase!;

            var buffer = new System.IO.MemoryStream();
            using (var json = new Utf8JsonWriter(buffer))
            {
                json.WriteStartObject();
                json.WriteString("type", "about:blank");
                json.WriteNumber("status", status);
                json.WriteString("title", title);
                if (detail.Length > 0)
                {
                    json.WriteString("detail", detail);
                }
                json.WriteEndObject();
            }

            var replaced = new ByteArrayContent(buffer.ToArray());
            replaced.Headers.ContentType = new MediaTypeHeaderValue("application/problem+json") { CharSet = Encoding.UTF8.WebName };
            response.Content?.Dispose();
            response.Content = replaced;
            return response;
        }

        private static bool IsJson(MediaTypeHeaderValue? type)
        {
            var mime = type?.MediaType;
            return mime != null
                && (string.Equals(mime, "application/json", System.StringComparison.OrdinalIgnoreCase)
                    || mime.EndsWith("+json", System.StringComparison.OrdinalIgnoreCase));
        }
    }
}
