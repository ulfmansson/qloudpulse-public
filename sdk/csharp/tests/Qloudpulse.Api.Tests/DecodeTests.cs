using System.Net;
using Microsoft.Kiota.Abstractions;
using Qloudpulse.Api.Generated.Models;
using Xunit;

namespace Qloudpulse.Api.Tests;

/// <summary>Answers the library has to survive, decoded end to end through Kiota's generated models.</summary>
public class DecodeTests
{
    [Fact]
    public async Task AnExportWithNullsAnUnknownFieldAndNewEnumValues()
    {
        var stub = new StubHandler().Then(HttpStatusCode.OK, """
            {
              "id": "0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30",
              "kind": "parquet",
              "from": "2026-01",
              "to": "2026-10",
              "state": "archived",
              "reason": null,
              "requestedAt": "2026-11-17T09:12:03Z",
              "startedAt": null,
              "finishedAt": null,
              "expiresAt": "2026-11-24T09:12:03Z",
              "fileName": null,
              "sizeBytes": null,
              "file": null,
              "region": "eu-north-1"
            }
            """);
        var (client, _) = Stub.Client(stub);

        var export = await client.V1.Exports[Stub.ExportId].GetAsync();

        Assert.NotNull(export);
        Assert.Equal(Stub.ExportId, export.Id);
        // x-extensible-enum fields are strings, so a value added since is read as it is.
        Assert.Equal("parquet", export.Kind);
        Assert.Equal("archived", export.State);
        Assert.Null(export.Reason);
        Assert.Null(export.StartedAt);
        Assert.Null(export.FinishedAt);
        Assert.Null(export.FileName);
        Assert.Null(export.SizeBytes);
        Assert.Null(export.File);
        Assert.Equal(new DateTimeOffset(2026, 11, 17, 9, 12, 3, TimeSpan.Zero), export.RequestedAt);
        Assert.Equal("eu-north-1", export.AdditionalData["region"]);
        Assert.Equal($"https://api.qloudpulse.com/v1/exports/{Stub.ExportId}", stub.Sent[0].Uri.ToString());
    }

    [Fact]
    public async Task AnExportOf5GiB()
    {
        var stub = new StubHandler().Then(HttpStatusCode.OK, """
            {"id": "0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30", "kind": "everything", "state": "ready", "sizeBytes": 5368709120}
            """);
        var (client, _) = Stub.Client(stub);

        var export = await client.V1.Exports[Stub.ExportId].GetAsync();

        Assert.Equal(5L * 1024 * 1024 * 1024, export!.SizeBytes);
    }

    [Fact]
    public async Task AllocationDailyWithBillStatusNullAndCorrected()
    {
        var stub = new StubHandler().Then(HttpStatusCode.OK, """
            {
              "key": "Team", "value": "payments", "from": "2026-11-01", "to": "2026-11-04", "currency": "USD",
              "days": [
                {"day": "2026-11-01", "direct": "10.5", "shared": "1.25", "total": "11.75", "billStatus": "final"},
                {"day": "2026-11-02", "direct": "9", "shared": "1", "total": "10", "billStatus": null},
                {"day": "2026-11-03", "direct": "8", "shared": "0", "total": "8", "billStatus": "corrected"}
              ]
            }
            """);
        var (client, _) = Stub.Client(stub);

        var daily = await client.V1.Allocation.Daily.GetAsync(c =>
        {
            c.QueryParameters.Value = "payments";
            c.QueryParameters.From = new Date(2026, 11, 1);
            c.QueryParameters.To = new Date(2026, 11, 4);
        });

        Assert.NotNull(daily?.Days);
        Assert.Equal(new[] { "final", null, "corrected" }, daily.Days.Select(d => d.BillStatus));
        Assert.Equal("11.75", daily.Days[0].Total);
        Assert.Equal(new Date(2026, 11, 1), daily.Days[0].Day);
        var uri = stub.Sent[0].Uri;
        Assert.Equal("/v1/allocation/daily", uri.AbsolutePath);
        Assert.Contains("value=payments", uri.Query);
        Assert.Contains("from=2026-11-01", uri.Query);
    }

    [Fact]
    public async Task AProblemWithATypeItDoesNotKnow()
    {
        const string newType = "https://qloudpulse.com/api-reference.html#problem-something-new";
        var stub = new StubHandler().Then(HttpStatusCode.NotFound, $$"""
            {"type": "{{newType}}", "title": "Something new", "status": 404, "detail": "No such thing.",
             "instance": "/v1/exports/{{Stub.ExportId}}", "hint": "x"}
            """, "application/problem+json");
        var (client, _) = Stub.Client(stub);

        var problem = await Assert.ThrowsAsync<Problem>(() => client.V1.Exports[Stub.ExportId].GetAsync());

        Assert.Equal(newType, problem.Type);
        Assert.DoesNotContain(newType, ProblemTypes.All);
        Assert.Equal(404, problem.Status);
        Assert.Equal(404, problem.ResponseStatusCode);
        Assert.Equal("No such thing.", problem.Detail);
        Assert.Equal("x", problem.AdditionalData["hint"]);
        Assert.Equal($"Problem 404 Something new: No such thing. ({newType})", problem.ToString());
    }
}
