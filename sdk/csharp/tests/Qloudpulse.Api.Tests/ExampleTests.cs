using System.Net;
using Qloudpulse.Api.Generated.Models;
using Qloudpulse.Api.Generated.V1.Events;
using Xunit;

namespace Qloudpulse.Api.Tests;

/// <summary>The README's two examples, as written there, against a stand-in for the API.</summary>
public class ExampleTests
{
    [Fact]
    public async Task TheApiKeyExample()
    {
        var stub = new StubHandler().Then(HttpStatusCode.OK, """
            {"report": "aws-cost-by-source", "from": "2026-11-16T00:00:00Z", "to": "2026-11-18T00:00:00Z",
             "dimensions": ["source"], "measures": [], "rows": [{"dimensions": {"source": "main"}, "measures": {"cost": "12.5"}}]}
            """);
        var (client, _) = Stub.Client(stub);
        var output = new StringWriter();

        try
        {
            var rows = await client.V1.Reports["aws-cost-by-source"].GetAsync(request =>
            {
                request.QueryParameters.From = DateTimeOffset.Parse("2026-11-16T00:00:00Z");
                request.QueryParameters.To = DateTimeOffset.Parse("2026-11-18T00:00:00Z");
            });
            foreach (var row in rows!.RowsProp!)
            {
                output.WriteLine(string.Join(", ", row.Dimensions!.AdditionalData));
            }
        }
        catch (Problem p) when (p.Type == ProblemTypes.NotAnApiKey)
        {
            output.WriteLine("The key was rotated or removed: " + p.Detail);
        }

        Assert.Equal("[source, main]", output.ToString().Trim());
        Assert.Equal("/v1/reports/aws-cost-by-source", stub.Sent[0].Uri.AbsolutePath);
    }

    [Fact]
    public async Task TheApiKeyExampleCatchesARotatedKey()
    {
        var stub = new StubHandler().Then(HttpStatusCode.Unauthorized, $$"""
            {"type": "{{ProblemTypes.NotAnApiKey}}", "title": "Not an API key", "status": 401, "detail": "This key was removed."}
            """, "application/problem+json");
        var (client, _) = Stub.Client(stub);

        var p = await Assert.ThrowsAsync<Problem>(() => client.V1.Reports["aws-cost-by-source"].GetAsync());

        Assert.True(p.Type == ProblemTypes.NotAnApiKey);
    }

    [Fact]
    public async Task TheEventSourceExample()
    {
        var stub = new StubHandler().Then(HttpStatusCode.Accepted, """{"taken": 1}""");
        var (client, _) = Stub.Client(stub, Stub.EventToken);

        await client.V1.Events.PostAsync(new EventsRequestBuilder.EventsPostRequestBody
        {
            Event = new Event { Type = Event_type.Deploy, Service = "payments", Title = "payments 1.42.0" },
        });

        Assert.Equal("/v1/events", stub.Sent[0].Uri.AbsolutePath);
        Assert.Equal("Bearer " + Stub.EventToken, stub.Sent[0].Authorization);
        Assert.Contains("\"type\":\"deploy\"", stub.Sent[0].Body);
        Assert.Contains("\"service\":\"payments\"", stub.Sent[0].Body);
    }
}
