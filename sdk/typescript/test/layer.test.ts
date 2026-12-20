// The thin layer against a stubbed fetch: the token and its host, refusals, 429s and deprecation warnings.
import { test, beforeEach } from "node:test";
import assert from "node:assert/strict";
import { createClient, isProblemError, ProblemError, ProblemType, ABOUT_BLANK } from "../src/index.js";
import { resetDeprecationReported, retryAfterMs } from "../src/middleware.js";
import { API_KEY, SOURCE_TOKEN, json, recordingSleep, stubFetch } from "./stub.js";

const reports = { reports: [] };

async function refusal(promise: Promise<unknown>): Promise<ProblemError> {
  const error = await promise.then(
    () => assert.fail("expected a refusal"),
    (e: unknown) => e,
  );
  assert.ok(isProblemError(error), `expected a ProblemError, got ${String(error)}`);
  return error;
}

// --- the token ---

test("refuses a token that is neither qpk_ nor qpev_", () => {
  for (const token of ["", "Bearer qpk_x", "qpx_abc", "qpk_", "sk_live_abc", "qpk_a b"]) {
    assert.throws(() => createClient(token), TypeError, token);
  }
});

test("an API key is sent as a bearer token to the default host", async () => {
  const { fetch, sent } = stubFetch(json(reports));
  await createClient(API_KEY, { fetch }).v1.reports.get();
  assert.equal(sent[0]!.url, "https://api.qloudpulse.com/v1/reports");
  assert.equal(sent[0]!.headers.get("authorization"), `Bearer ${API_KEY}`);
});

test("a source token is sent as a bearer token with a POST of events", async () => {
  const { fetch, sent } = stubFetch(json({ accepted: 1 }, 202));
  await createClient(SOURCE_TOKEN, { fetch }).v1.events.post({ title: "payments 1.2", type: "deploy", service: "payments", at: new Date("2026-12-20T09:00:00Z") });
  assert.equal(sent[0]!.method, "POST");
  assert.equal(sent[0]!.url, "https://api.qloudpulse.com/v1/events");
  assert.equal(sent[0]!.headers.get("authorization"), `Bearer ${SOURCE_TOKEN}`);
  assert.equal(JSON.parse(sent[0]!.body!).title, "payments 1.2");
});

test("a self-hosted base URL is used, path and all", async () => {
  const { fetch, sent } = stubFetch(json(reports));
  await createClient(API_KEY, { fetch, baseUrl: "https://qloudpulse.example.com/api/" }).v1.reports.get();
  assert.equal(sent[0]!.url, "https://qloudpulse.example.com/api/v1/reports");
  assert.equal(sent[0]!.headers.get("authorization"), `Bearer ${API_KEY}`);
});

test("refuses a base URL over plain http, or one with a user name or a query", () => {
  assert.throws(() => createClient(API_KEY, { baseUrl: "http://api.qloudpulse.com" }));
  assert.throws(() => createClient(API_KEY, { baseUrl: "https://someone@api.qloudpulse.com" }), TypeError);
  assert.throws(() => createClient(API_KEY, { baseUrl: "https://api.qloudpulse.com/?x=1" }), TypeError);
});

test("plain http is allowed to localhost, for a local install", async () => {
  const { fetch, sent } = stubFetch(json(reports));
  await createClient(API_KEY, { fetch, baseUrl: "http://localhost:8080" }).v1.reports.get();
  assert.equal(sent[0]!.url, "http://localhost:8080/v1/reports");
  assert.equal(sent[0]!.headers.get("authorization"), `Bearer ${API_KEY}`);
});

test("the token does not follow a redirect to another host", async () => {
  const { fetch, sent } = stubFetch(
    new Response(null, { status: 302, headers: { location: "https://elsewhere.example.net/v1/reports" } }),
    json(reports),
  );
  await createClient(API_KEY, { fetch }).v1.reports.get();
  assert.equal(sent.length, 2);
  assert.equal(sent[0]!.headers.get("authorization"), `Bearer ${API_KEY}`);
  assert.equal(sent[1]!.url, "https://elsewhere.example.net/v1/reports");
  assert.equal(sent[1]!.headers.get("authorization"), null);
});

test("the token follows a redirect on the same host", async () => {
  const { fetch, sent } = stubFetch(new Response(null, { status: 307, headers: { location: "/v1/reports?moved=1" } }), json(reports));
  await createClient(API_KEY, { fetch }).v1.reports.get();
  assert.equal(sent[1]!.url, "https://api.qloudpulse.com/v1/reports?moved=1");
  assert.equal(sent[1]!.headers.get("authorization"), `Bearer ${API_KEY}`);
});

// --- refusals ---

test("a documented refusal is a ProblemError with the contract's type", async () => {
  const { fetch } = stubFetch(
    json({ type: ProblemType.notAnApiKey, title: "Not an API key", status: 401, detail: "Send one of your company's qpk_ keys." }, 401),
  );
  const error = await refusal(createClient(API_KEY, { fetch }).v1.reports.get());
  assert.equal(error.type, ProblemType.notAnApiKey);
  assert.equal(error.status, 401);
  assert.equal(error.title, "Not an API key");
  assert.match(error.message, /401 Not an API key/);
  assert.ok(error.stack);
});

test("an undocumented status with problem details is the same ProblemError", async () => {
  // GET /v1/reports documents 401 and 429 only.
  const { fetch } = stubFetch(json({ type: ProblemType.storageUnreachable, title: "Storage unreachable", status: 503 }, 503));
  const error = await refusal(createClient(API_KEY, { fetch }).v1.reports.get());
  assert.equal(error.type, ProblemType.storageUnreachable);
  assert.equal(error.status, 503);
  assert.equal(error.responseStatusCode, 503);
});

test("an undocumented status with an HTML page is a ProblemError of type about:blank", async () => {
  const { fetch } = stubFetch(new Response("<html>Bad gateway</html>", { status: 502, statusText: "Bad Gateway", headers: { "content-type": "text/html" } }));
  const error = await refusal(createClient(API_KEY, { fetch }).v1.reports.get());
  assert.equal(error.type, ABOUT_BLANK);
  assert.equal(error.status, 502);
  assert.equal(error.title, "Bad Gateway");
});

test("an undocumented status with no body is a ProblemError of type about:blank", async () => {
  const { fetch } = stubFetch(new Response(null, { status: 500 }));
  const error = await refusal(createClient(API_KEY, { fetch }).v1.reports.get());
  assert.equal(error.type, ABOUT_BLANK);
  assert.equal(error.status, 500);
});

test("a problem body that lacks status gets the HTTP status", async () => {
  const { fetch } = stubFetch(json({ type: "https://qloudpulse.com/api-reference.html#problem-new" }, 418));
  const error = await refusal(createClient(API_KEY, { fetch }).v1.reports.get());
  assert.equal(error.status, 418);
});

test("POST /v1/events' 400 with the refused events is raised as Kiota's Ingested, not a Problem", async () => {
  const { fetch } = stubFetch(json({ accepted: 0, problems: [{ index: 0, reasons: ["title is empty"] }] }, 400));
  const error = await createClient(SOURCE_TOKEN, { fetch })
    .v1.events.post({ title: "", type: "deploy" })
    .then(
      () => assert.fail("expected a refusal"),
      (e: unknown) => e,
    );
  assert.ok(!isProblemError(error));
  assert.equal((error as { responseStatusCode?: number }).responseStatusCode, 400);
  assert.deepEqual((error as { problems?: { index?: number }[] }).problems?.[0]?.index, 0);
});

// --- 429 ---

const rateLimited = (retryAfter?: string) =>
  json({ type: ProblemType.rateLimited, title: "Too many requests", status: 429 }, 429, retryAfter === undefined ? {} : { "retry-after": retryAfter });

test("a 429 is sent again after its Retry-After", async () => {
  const { waits, sleep } = recordingSleep();
  const { fetch, sent } = stubFetch(rateLimited("2"), rateLimited("1"), json(reports));
  const answer = await createClient(API_KEY, { fetch, sleep }).v1.reports.get();
  assert.ok(answer);
  assert.equal(sent.length, 3);
  assert.deepEqual(waits, [2000, 1000]);
});

test("a POST is sent again with its body", async () => {
  const { sleep } = recordingSleep();
  const { fetch, sent } = stubFetch(rateLimited("1"), json({ accepted: 1 }, 202));
  await createClient(SOURCE_TOKEN, { fetch, sleep }).v1.events.post({ title: "again", type: "deploy" });
  assert.equal(sent.length, 2);
  assert.equal(sent[1]!.body, sent[0]!.body);
  assert.equal(JSON.parse(sent[1]!.body!).title, "again");
});

test("a 429 is raised once the retries are spent", async () => {
  const { waits, sleep } = recordingSleep();
  const { fetch, sent } = stubFetch(rateLimited("1"), rateLimited("1"), rateLimited("1"));
  const error = await refusal(createClient(API_KEY, { fetch, sleep, maxRetries: 2 }).v1.reports.get());
  assert.equal(sent.length, 3);
  assert.equal(waits.length, 2);
  assert.equal(error.type, ProblemType.rateLimited);
  assert.equal(error.status, 429);
});

test("maxRetries 0 raises the first 429", async () => {
  const { waits, sleep } = recordingSleep();
  const { fetch, sent } = stubFetch(rateLimited("1"));
  await refusal(createClient(API_KEY, { fetch, sleep, maxRetries: 0 }).v1.reports.get());
  assert.equal(sent.length, 1);
  assert.equal(waits.length, 0);
});

test("a Retry-After longer than maxRetryAfterSeconds is raised at once", async () => {
  const { waits, sleep } = recordingSleep();
  const { fetch, sent } = stubFetch(rateLimited("600"));
  const error = await refusal(createClient(API_KEY, { fetch, sleep }).v1.reports.get());
  assert.equal(sent.length, 1);
  assert.equal(waits.length, 0);
  assert.equal(error.responseHeaders["retry-after"]?.[0], "600");
});

test("a 429 without Retry-After waits a minute", async () => {
  const { waits, sleep } = recordingSleep();
  const { fetch } = stubFetch(rateLimited(), json(reports));
  await createClient(API_KEY, { fetch, sleep }).v1.reports.get();
  assert.deepEqual(waits, [60_000]);
});

test("Retry-After is read as seconds or as an HTTP date", () => {
  const now = Date.parse("2026-12-20T10:00:00Z");
  assert.equal(retryAfterMs("30", now), 30_000);
  assert.equal(retryAfterMs("Sun, 20 Dec 2026 10:00:05 GMT", now), 5_000);
  assert.equal(retryAfterMs("Sun, 20 Dec 2026 09:00:00 GMT", now), 0);
  assert.equal(retryAfterMs("soon", now), undefined);
  assert.equal(retryAfterMs(null, now), undefined);
});

test("a 503 is not retried", async () => {
  const { waits, sleep } = recordingSleep();
  const { fetch, sent } = stubFetch(json({ type: ProblemType.storageUnreachable, status: 503 }, 503, { "retry-after": "1" }));
  await refusal(createClient(API_KEY, { fetch, sleep }).v1.reports.get());
  assert.equal(sent.length, 1);
  assert.equal(waits.length, 0);
});

// --- Deprecation and Sunset ---

function collectWarnings() {
  const warnings: Error[] = [];
  const listener = (w: Error) => void warnings.push(w);
  process.on("warning", listener);
  return { warnings, stop: () => process.off("warning", listener) };
}

const tick = () => new Promise((resolve) => setImmediate(resolve));

beforeEach(() => resetDeprecationReported());

test("a Deprecation header is reported once per process", async () => {
  const { warnings, stop } = collectWarnings();
  try {
    const headers = { deprecation: "@1798761600", sunset: "Mon, 01 Jan 2029 00:00:00 GMT" };
    const { fetch } = stubFetch(json(reports, 200, headers), json(reports, 200, headers), json(reports, 200, headers));
    const qp = createClient(API_KEY, { fetch });
    await qp.v1.reports.get();
    await qp.v1.reports.get();
    await createClient(API_KEY, { fetch }).v1.reports.get();
    await tick();
    const ours = warnings.filter((w) => (w as Error & { code?: string }).code === "QLOUDPULSE_API_DEPRECATED");
    assert.equal(ours.length, 1);
    assert.equal(ours[0]!.name, "DeprecationWarning");
    assert.match(ours[0]!.message, /\/v1\/reports answered with Deprecation: @1798761600, Sunset: Mon, 01 Jan 2029/);
  } finally {
    stop();
  }
});

test("a Sunset header alone is reported too", async () => {
  const { warnings, stop } = collectWarnings();
  try {
    const { fetch } = stubFetch(json(reports, 200, { sunset: "Mon, 01 Jan 2029 00:00:00 GMT" }));
    await createClient(API_KEY, { fetch }).v1.reports.get();
    await tick();
    assert.equal(warnings.filter((w) => (w as Error & { code?: string }).code === "QLOUDPULSE_API_DEPRECATED").length, 1);
  } finally {
    stop();
  }
});

test("no warning without the headers", async () => {
  const { warnings, stop } = collectWarnings();
  try {
    const { fetch } = stubFetch(json(reports));
    await createClient(API_KEY, { fetch }).v1.reports.get();
    await tick();
    assert.equal(warnings.filter((w) => (w as Error & { code?: string }).code === "QLOUDPULSE_API_DEPRECATED").length, 0);
  } finally {
    stop();
  }
});
