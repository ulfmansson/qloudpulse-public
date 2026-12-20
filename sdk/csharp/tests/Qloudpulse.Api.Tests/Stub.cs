using System.Net;
using System.Net.Http.Headers;
using System.Text;
using Microsoft.Extensions.Logging;
using Qloudpulse.Api.Generated;

namespace Qloudpulse.Api.Tests;

/// <summary>A request as it reached the wire: what the stub saw.</summary>
internal sealed record Sent(HttpMethod Method, Uri Uri, string? Authorization, string? Body);

/// <summary>
/// The HttpMessageHandler under the client: answers each request with the next of its responses (the last one again
/// when they run out) and records what it was sent.
/// </summary>
internal sealed class StubHandler : HttpMessageHandler
{
    private readonly Queue<Func<HttpRequestMessage, HttpResponseMessage>> _responses = new();
    private Func<HttpRequestMessage, HttpResponseMessage>? _last;

    public List<Sent> Sent { get; } = new();

    public StubHandler Then(Func<HttpRequestMessage, HttpResponseMessage> response)
    {
        _responses.Enqueue(response);
        return this;
    }

    public StubHandler Then(HttpStatusCode status, string? body = null, string contentType = "application/json", params (string Name, string Value)[] headers) =>
        Then(_ => Response(status, body, contentType, headers));

    protected override async Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken cancellationToken)
    {
        var body = request.Content == null ? null : await request.Content.ReadAsStringAsync(cancellationToken);
        Sent.Add(new Sent(request.Method, request.RequestUri!, request.Headers.Authorization?.ToString(), body));
        var next = _responses.Count > 0 ? _responses.Dequeue() : _last ?? throw new InvalidOperationException("no response stubbed");
        _last = next;
        var response = next(request);
        response.RequestMessage = request;
        return response;
    }

    public static HttpResponseMessage Response(HttpStatusCode status, string? body = null, string contentType = "application/json", params (string Name, string Value)[] headers)
    {
        var response = new HttpResponseMessage(status);
        if (body != null)
        {
            response.Content = new StringContent(body, Encoding.UTF8);
            response.Content.Headers.ContentType = new MediaTypeHeaderValue(contentType);
        }
        foreach (var (name, value) in headers)
        {
            response.Headers.TryAddWithoutValidation(name, value);
        }
        return response;
    }
}

internal static class Stub
{
    public const string ApiKey = "qpk_test_0123456789abcdef";
    public const string EventToken = "qpev_test_0123456789abcdef";
    public static readonly Guid ExportId = Guid.Parse("0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30");

    /// <summary>A client on a stub, whose retry waits are recorded instead of waited.</summary>
    public static (QloudpulseClient Client, List<TimeSpan> Waits) Client(StubHandler stub, string token = ApiKey, Action<QloudpulseClientOptions>? configure = null)
    {
        var options = new QloudpulseClientOptions { InnerHandler = stub };
        configure?.Invoke(options);
        var waits = new List<TimeSpan>();
        var client = QloudpulseClientFactory.Create(token, options, (wait, _) =>
        {
            waits.Add(wait);
            return Task.CompletedTask;
        });
        return (client, waits);
    }
}

/// <summary>An ILogger that keeps what it is given.</summary>
internal sealed class ListLogger : ILogger
{
    public List<(LogLevel Level, string Message)> Entries { get; } = new();

    public IDisposable? BeginScope<TState>(TState state) where TState : notnull => null;

    public bool IsEnabled(LogLevel logLevel) => true;

    public void Log<TState>(LogLevel logLevel, EventId eventId, TState state, Exception? exception, Func<TState, Exception?, string> formatter) =>
        Entries.Add((logLevel, formatter(state, exception)));
}
