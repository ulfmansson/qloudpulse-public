using System.Diagnostics;
using System.Net;
using Microsoft.Extensions.Logging;
using Microsoft.Kiota.Abstractions;
using Qloudpulse.Api.Generated.Models;
using Qloudpulse.Api.Generated.V1.Events;
using Qloudpulse.Api.Generated.V1.Exports;
using Xunit;

namespace Qloudpulse.Api.Tests;

/// <summary>The hand-written layer: tokens, refusals and 429s, against a stubbed HttpMessageHandler.</summary>
public class LayerTests
{
    private const string ExportJson = """{"id": "0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30", "kind": "focus", "state": "queued"}""";

    [Fact]
    public async Task TheTokenGoesToTheBaseUrlAsABearerToken()
    {
        var stub = new StubHandler().Then(HttpStatusCode.OK, ExportJson);
        var (client, _) = Stub.Client(stub, Stub.EventToken, o => o.BaseUrl = new Uri("https://qloudpulse.example.com/"));

        await client.V1.Exports[Stub.ExportId].GetAsync();

        Assert.Equal("Bearer " + Stub.EventToken, stub.Sent[0].Authorization);
        Assert.Equal($"https://qloudpulse.example.com/v1/exports/{Stub.ExportId}", stub.Sent[0].Uri.ToString());
    }

    [Theory]
    [InlineData("")]
    [InlineData("qpk_")]
    [InlineData("qpev_")]
    [InlineData("sk_live_abc")]
    [InlineData("Bearer qpk_abc")]
    [InlineData("qpk_abc\r\nX-Other: 1")]
    [InlineData("qpk_abc def")]
    public void ATokenThatIsNotQloudpulsesIsRefused(string token)
    {
        Assert.Throws<ArgumentException>(() => QloudpulseClientFactory.Create(token));
    }

    [Theory]
    [InlineData("http://api.qloudpulse.com")]
    [InlineData("http://10.0.0.1:8080")]
    [InlineData("ftp://api.qloudpulse.com")]
    [InlineData("https://api.qloudpulse.com/?a=b")]
    public void ABaseUrlThatWouldLeakTheTokenIsRefused(string baseUrl)
    {
        Assert.Throws<ArgumentException>(() =>
            QloudpulseClientFactory.Create(Stub.ApiKey, new QloudpulseClientOptions { BaseUrl = new Uri(baseUrl) }));
    }

    [Fact]
    public void ABaseUrlWithUserInfoIsRefused()
    {
        var withUser = new UriBuilder("https://api.qloudpulse.com") { UserName = "someone", Password = "x" }.Uri;
        Assert.Throws<ArgumentException>(() =>
            QloudpulseClientFactory.Create(Stub.ApiKey, new QloudpulseClientOptions { BaseUrl = withUser }));
    }

    [Theory]
    [InlineData("http://localhost:8080")]
    [InlineData("http://127.0.0.1:8080")]
    [InlineData("http://[::1]:8080")]
    public async Task PlainHttpIsTakenForLoopbackOnly(string baseUrl)
    {
        var stub = new StubHandler().Then(HttpStatusCode.OK, ExportJson);
        var (client, _) = Stub.Client(stub, configure: o => o.BaseUrl = new Uri(baseUrl));

        await client.V1.Exports[Stub.ExportId].GetAsync();

        Assert.Equal("Bearer " + Stub.ApiKey, stub.Sent[0].Authorization);
    }

    [Fact]
    public async Task TheTokenDoesNotFollowARedirectToAnotherHost()
    {
        var stub = new StubHandler()
            .Then(HttpStatusCode.Found, null, headers: ("Location", "https://files.example.com/exports/a.zip"))
            .Then(HttpStatusCode.OK, ExportJson);
        var (client, _) = Stub.Client(stub);

        await client.V1.Exports[Stub.ExportId].GetAsync();

        Assert.Equal(2, stub.Sent.Count);
        Assert.Equal("Bearer " + Stub.ApiKey, stub.Sent[0].Authorization);
        Assert.Equal("files.example.com", stub.Sent[1].Uri.Host);
        Assert.Null(stub.Sent[1].Authorization);
    }

    [Fact]
    public async Task TheTokenDoesNotFollowARedirectToPlainHttpOnTheSameHost()
    {
        var stub = new StubHandler()
            .Then(HttpStatusCode.Found, null, headers: ("Location", "http://api.qloudpulse.com/v1/elsewhere"))
            .Then(HttpStatusCode.OK, ExportJson);
        var (client, _) = Stub.Client(stub);

        try
        {
            await client.V1.Exports[Stub.ExportId].GetAsync();
        }
        catch (Exception)
        {
            // Kiota may refuse an https -> http redirect itself; either way the token is not sent over http.
        }

        Assert.All(stub.Sent.Where(s => s.Uri.Scheme == "http"), s => Assert.Null(s.Authorization));
    }

    [Fact]
    public async Task TheTokenFollowsARedirectOnTheSameHost()
    {
        var stub = new StubHandler()
            .Then(HttpStatusCode.TemporaryRedirect, null, headers: ("Location", $"/v1/exports/{Stub.ExportId}?again=1"))
            .Then(HttpStatusCode.OK, ExportJson);
        var (client, _) = Stub.Client(stub);

        await client.V1.Exports[Stub.ExportId].GetAsync();

        Assert.Equal(2, stub.Sent.Count);
        Assert.Equal("Bearer " + Stub.ApiKey, stub.Sent[1].Authorization);
    }

    [Fact]
    public async Task ADocumentedRefusalIsAProblem()
    {
        var stub = new StubHandler().Then(HttpStatusCode.NotFound, $$"""
            {"type": "{{ProblemTypes.NoSuchExport}}", "title": "No such export", "status": 404, "detail": "There is no export with that id."}
            """, "application/problem+json");
        var (client, _) = Stub.Client(stub);

        var problem = await Assert.ThrowsAsync<Problem>(() => client.V1.Exports[Stub.ExportId].GetAsync());

        Assert.Equal(ProblemTypes.NoSuchExport, problem.Type);
        Assert.Equal(404, problem.Status);
        Assert.Contains(ProblemTypes.NoSuchExport, ProblemTypes.All);
    }

    [Fact]
    public async Task AnUndocumentedStatusIsAProblem()
    {
        var stub = new StubHandler().Then((HttpStatusCode)418, """
            {"type": "https://qloudpulse.com/api-reference.html#problem-teapot", "title": "Teapot", "status": 418}
            """, "application/problem+json");
        var (client, _) = Stub.Client(stub);

        var problem = await Assert.ThrowsAsync<Problem>(() => client.V1.Exports[Stub.ExportId].GetAsync());

        Assert.Equal(418, problem.Status);
        Assert.Equal("Teapot", problem.Title);
        Assert.Equal(418, problem.ResponseStatusCode);
    }

    [Fact]
    public async Task AnHtmlRefusalIsAnAboutBlankProblem()
    {
        var stub = new StubHandler().Then(HttpStatusCode.BadGateway, "<html><body>502 Bad Gateway</body></html>", "text/html");
        var (client, _) = Stub.Client(stub);

        var problem = await Assert.ThrowsAsync<Problem>(() => client.V1.Exports[Stub.ExportId].GetAsync());

        Assert.Equal("about:blank", problem.Type);
        Assert.Equal(502, problem.Status);
        Assert.Equal(502, problem.ResponseStatusCode);
        Assert.Equal("Bad Gateway", problem.Title);
        Assert.Contains("502 Bad Gateway", problem.Detail);
    }

    [Fact]
    public async Task AnEmptyRefusalIsAnAboutBlankProblem()
    {
        var stub = new StubHandler().Then(HttpStatusCode.InternalServerError);
        var (client, _) = Stub.Client(stub);

        var problem = await Assert.ThrowsAsync<Problem>(() => client.V1.Exports.GetAsync());

        Assert.Equal("about:blank", problem.Type);
        Assert.Equal(500, problem.Status);
        Assert.Null(problem.Detail);
    }

    [Fact]
    public async Task AJsonRefusalThatIsNotAnObjectIsAProblem()
    {
        var stub = new StubHandler().Then(HttpStatusCode.ServiceUnavailable, "[\"down\"]");
        var (client, _) = Stub.Client(stub);

        var problem = await Assert.ThrowsAsync<Problem>(() => client.V1.Exports.GetAsync());

        Assert.Equal(503, problem.ResponseStatusCode);
    }

    [Fact]
    public async Task EventsOwn400IsItsOwnType()
    {
        var stub = new StubHandler().Then(HttpStatusCode.BadRequest, $$"""
            {"type": "{{ProblemTypes.EventsRefused}}", "title": "Refused: nothing was taken", "status": 400, "taken": 0,
             "problems": [{"index": 0, "detail": "service is required"}]}
            """, "application/problem+json");
        var (client, _) = Stub.Client(stub, Stub.EventToken);

        var refused = await Assert.ThrowsAsync<Ingested400Error>(() => client.V1.Events.PostAsync(
            new EventsRequestBuilder.EventsPostRequestBody { Event = new Event { Id = "deploy-1" } }));

        Assert.Equal(ProblemTypes.EventsRefused, refused.Type);
        Assert.Equal(0, refused.Taken);
        Assert.Single(refused.Problems!);
    }

    [Fact]
    public async Task A429IsRetriedAfterRetryAfterThenThrown()
    {
        var stub = new StubHandler().Then(HttpStatusCode.TooManyRequests, $$"""
            {"type": "{{ProblemTypes.RateLimited}}", "title": "Rate limited", "status": 429}
            """, "application/problem+json", ("Retry-After", "7"));
        var (client, waits) = Stub.Client(stub);

        var problem = await Assert.ThrowsAsync<Problem>(() => client.V1.Exports[Stub.ExportId].GetAsync());

        Assert.Equal(ProblemTypes.RateLimited, problem.Type);
        Assert.Equal(4, stub.Sent.Count); // the first and 3 retries
        Assert.Equal(new[] { TimeSpan.FromSeconds(7), TimeSpan.FromSeconds(7), TimeSpan.FromSeconds(7) }, waits);
    }

    [Fact]
    public async Task A429IsRetriedWithItsBodyAndThenSucceeds()
    {
        var stub = new StubHandler()
            .Then(HttpStatusCode.TooManyRequests, null, headers: ("Retry-After", "1"))
            .Then(HttpStatusCode.Accepted, ExportJson);
        var (client, waits) = Stub.Client(stub);

        var export = await client.V1.Exports.PostAsync(new ExportsPostRequestBody
        {
            Kind = ExportsPostRequestBody_kind.Focus, From = "2026-01", To = "2026-10",
        });

        Assert.Equal("queued", export!.State);
        Assert.Equal(2, stub.Sent.Count);
        Assert.Contains("\"kind\":\"focus\"", stub.Sent[0].Body);
        Assert.Equal(stub.Sent[0].Body, stub.Sent[1].Body);
        Assert.Equal("Bearer " + Stub.ApiKey, stub.Sent[1].Authorization);
        Assert.Equal(new[] { TimeSpan.FromSeconds(1) }, waits);
    }

    [Fact]
    public async Task ARetryAfterLongerThanTheMostItWaitsIsThrownAtOnce()
    {
        var stub = new StubHandler().Then(HttpStatusCode.TooManyRequests, null, headers: ("Retry-After", "3600"));
        var (client, waits) = Stub.Client(stub);

        var problem = await Assert.ThrowsAsync<Problem>(() => client.V1.Exports.GetAsync());

        Assert.Equal(429, problem.Status);
        Assert.Single(stub.Sent);
        Assert.Empty(waits);
    }

    [Fact]
    public async Task MaxRetriesZeroThrowsTheFirst429()
    {
        var stub = new StubHandler().Then(HttpStatusCode.TooManyRequests, null);
        var (client, waits) = Stub.Client(stub, configure: o => o.MaxRetries = 0);

        await Assert.ThrowsAsync<Problem>(() => client.V1.Exports.GetAsync());

        Assert.Single(stub.Sent);
        Assert.Empty(waits);
    }

    [Theory]
    [InlineData(HttpStatusCode.ServiceUnavailable)]
    [InlineData(HttpStatusCode.GatewayTimeout)]
    public async Task OnlyA429IsRetried(HttpStatusCode status)
    {
        var stub = new StubHandler().Then(status, null, headers: ("Retry-After", "1"));
        var (client, _) = Stub.Client(stub);

        await Assert.ThrowsAsync<Problem>(() => client.V1.Exports.PostAsync(new ExportsPostRequestBody
        {
            Kind = ExportsPostRequestBody_kind.Everything, From = "2026-01", To = "2026-10",
        }));

        Assert.Single(stub.Sent);
    }

    [Fact]
    public void RetryAfterReadsSecondsAndDates()
    {
        var now = new DateTimeOffset(2026, 12, 20, 12, 0, 0, TimeSpan.Zero);
        Assert.Equal(TimeSpan.FromSeconds(30), RateLimitRetryHandler.RetryAfter("30", now));
        Assert.Equal(TimeSpan.FromSeconds(90), RateLimitRetryHandler.RetryAfter("Sun, 20 Dec 2026 12:01:30 GMT", now));
        Assert.Equal(TimeSpan.Zero, RateLimitRetryHandler.RetryAfter("Sun, 20 Dec 2026 11:00:00 GMT", now));
        Assert.Equal(TimeSpan.FromSeconds(1), RateLimitRetryHandler.RetryAfter((string?)null, now));
        Assert.Equal(TimeSpan.FromSeconds(1), RateLimitRetryHandler.RetryAfter("soon", now));
        Assert.Equal(TimeSpan.MaxValue, RateLimitRetryHandler.RetryAfter("99999999999999999999999", now));
    }
}

/// <summary>
/// The once-per-process notice. Its tests are in one class, which xUnit runs one at a time, and no other test sends
/// the headers.
/// </summary>
public class DeprecationTests
{
    [Fact]
    public async Task DeprecationIsReportedOnceOnTheLogger()
    {
        DeprecationNoticeHandler.ResetForTests();
        var logger = new ListLogger();
        var stub = new StubHandler().Then(HttpStatusCode.OK, """{"exports": []}""", headers: new[]
        {
            ("Deprecation", "@1798761600"), ("Sunset", "Sat, 01 Jan 2028 00:00:00 GMT"),
        });
        var (client, _) = Stub.Client(stub, configure: o => o.Logger = logger);

        await client.V1.Exports.GetAsync();
        await client.V1.Exports.GetAsync();

        var (level, message) = Assert.Single(logger.Entries);
        Assert.Equal(LogLevel.Warning, level);
        Assert.Contains("GET /v1/exports is deprecated (Deprecation: @1798761600)", message);
        Assert.Contains("stops working at Sat, 01 Jan 2028 00:00:00 GMT", message);
    }

    [Fact]
    public async Task SunsetGoesToTraceWithoutALogger()
    {
        DeprecationNoticeHandler.ResetForTests();
        var listener = new ListListener();
        Trace.Listeners.Add(listener);
        try
        {
            var stub = new StubHandler().Then(HttpStatusCode.OK, """{"exports": []}""", headers: ("Sunset", "Sat, 01 Jan 2028 00:00:00 GMT"));
            var (client, _) = Stub.Client(stub);

            await client.V1.Exports.GetAsync();
            await client.V1.Exports.GetAsync();
        }
        finally
        {
            Trace.Listeners.Remove(listener);
        }

        var message = Assert.Single(listener.Messages);
        Assert.Contains("GET /v1/exports is going away and stops working at Sat, 01 Jan 2028 00:00:00 GMT", message);
    }

    private sealed class ListListener : TraceListener
    {
        public List<string> Messages { get; } = new();

        public override void Write(string? message)
        {
        }

        public override void WriteLine(string? message)
        {
            if (message != null && message.Contains("qloudpulse API"))
            {
                Messages.Add(message);
            }
        }

        public override void TraceEvent(TraceEventCache? eventCache, string source, TraceEventType eventType, int id, string? message)
        {
            if (message != null && message.Contains("qloudpulse API"))
            {
                Messages.Add(message);
            }
        }
    }
}
