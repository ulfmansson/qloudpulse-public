// Answers the library has to survive, decoded end to end through Kiota's generated models with a stubbed fetch.
import { test } from "node:test";
import assert from "node:assert/strict";
import { DateOnly } from "@microsoft/kiota-abstractions";
import { createClient, isProblemError, ProblemError } from "../src/index.js";
import { API_KEY, json, stubFetch } from "./stub.js";

const EXPORT_ID = "0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30";

test("an Export with null fields, a field it does not know and new values in its x-extensible-enum fields", async () => {
  const { fetch } = stubFetch(
    json({
      id: EXPORT_ID,
      kind: "parquet",
      from: "2026-01",
      to: "2026-10",
      state: "archived",
      reason: null,
      requestedAt: "2026-11-17T09:12:03Z",
      startedAt: null,
      finishedAt: null,
      expiresAt: "2026-11-24T09:12:03Z",
      fileName: null,
      sizeBytes: null,
      file: null,
      region: "eu-north-1",
    }),
  );
  const qp = createClient(API_KEY, { fetch });
  // Kiota names the contract's Export model ExportEscaped, as `export` is a TypeScript keyword.
  const exp = await qp.v1.exports.byId(EXPORT_ID).get();
  assert.ok(exp);
  assert.equal(exp.id, EXPORT_ID);
  assert.equal(exp.kind, "parquet");
  assert.equal(exp.state, "archived");
  // Kiota reads a JSON null as undefined: a null field is there to read, as "not set".
  assert.equal(exp.reason, undefined);
  assert.equal(exp.startedAt, undefined);
  assert.equal(exp.finishedAt, undefined);
  assert.equal(exp.fileName, undefined);
  assert.equal(exp.sizeBytes, undefined);
  assert.equal(exp.file, undefined);
  assert.deepEqual(exp.requestedAt, new Date("2026-11-17T09:12:03Z"));
  assert.equal(exp.additionalData?.region, "eu-north-1");
});

test("AllocationDaily with billStatus null and a value it does not know", async () => {
  const { fetch, sent } = stubFetch(
    json({
      key: "Team",
      value: "payments",
      from: "2026-11-01",
      to: "2026-11-04",
      currency: "USD",
      days: [
        { day: "2026-11-01", direct: "10.5", shared: "1.25", total: "11.75", billStatus: "final" },
        { day: "2026-11-02", direct: "9", shared: "1", total: "10", billStatus: null },
        { day: "2026-11-03", direct: "8", shared: "0", total: "8", billStatus: "corrected" },
      ],
    }),
  );
  const qp = createClient(API_KEY, { fetch });
  const daily = await qp.v1.allocation.daily.get({ queryParameters: { value: "payments", from: DateOnly.parse("2026-11-01"), to: DateOnly.parse("2026-11-04") } });
  assert.ok(daily?.days);
  assert.deepEqual(
    daily.days.map((d) => d.billStatus),
    ["final", undefined, "corrected"], // null reads as undefined
  );
  assert.equal(daily.days[0]!.total, "11.75");
  const url = new URL(sent[0]!.url);
  assert.equal(url.pathname, "/v1/allocation/daily");
  assert.equal(url.searchParams.get("value"), "payments");
  assert.equal(url.searchParams.get("from"), "2026-11-01");
});

test("a Problem with a type it does not know is raised with that type and its status", async () => {
  const newType = "https://qloudpulse.com/api-reference.html#problem-something-new";
  const { fetch } = stubFetch(
    json({ type: newType, title: "Something new", status: 404, detail: "No such thing.", instance: `/v1/exports/${EXPORT_ID}`, hint: "x" }, 404),
  );
  const qp = createClient(API_KEY, { fetch });
  const error = await qp.v1.exports
    .byId(EXPORT_ID)
    .get()
    .then(
      () => assert.fail("expected a refusal"),
      (e: unknown) => e,
    );
  assert.ok(isProblemError(error));
  assert.ok(error instanceof ProblemError && error instanceof Error);
  assert.equal(error.type, newType);
  assert.equal(error.status, 404);
  assert.equal(error.responseStatusCode, 404);
  assert.equal(error.detail, "No such thing.");
  assert.equal(error.additionalData?.hint, "x");
});
