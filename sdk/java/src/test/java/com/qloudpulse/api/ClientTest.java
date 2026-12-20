package com.qloudpulse.api;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.qloudpulse.api.generated.QloudpulseClient;
import com.qloudpulse.api.generated.models.Event;
import com.qloudpulse.api.generated.models.Export;
import com.qloudpulse.api.generated.models.Problem;
import com.qloudpulse.api.generated.v1.events.EventsRequestBuilder;
import java.io.IOException;
import java.io.InputStream;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.concurrent.TimeUnit;
import java.util.logging.Handler;
import java.util.logging.Level;
import java.util.logging.LogRecord;
import java.util.logging.Logger;
import okhttp3.mockwebserver.MockResponse;
import okhttp3.mockwebserver.MockWebServer;
import okhttp3.mockwebserver.RecordedRequest;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/** The thin layer against a stand-in for the API: no live API. */
class ClientTest {
    static final String KEY = "qpk_test-key";
    static final String SOURCE_TOKEN = "qpev_test-source";
    static final UUID EXPORT_ID = UUID.fromString("0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30");
    static final String EXPORT = """
            {"id": "0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30", "kind": "focus", "from": "2026-01", "to": "2026-10",
             "state": "queued", "requestedAt": "2026-11-17T09:12:03Z", "expiresAt": "2026-11-24T09:12:03Z"}
            """;

    MockWebServer api;
    final List<Duration> waits = new ArrayList<>();

    @BeforeEach
    void start() throws IOException {
        api = new MockWebServer();
        api.start();
        DeprecationNotice.resetForTests();
    }

    @AfterEach
    void stop() throws IOException {
        api.shutdown();
    }

    QloudpulseClient client(String token) {
        return client(Qloudpulse.builder(token));
    }

    QloudpulseClient client(Qloudpulse.Builder builder) {
        return builder.baseUrl(api.url("/").toString()).sleeper(waits::add).build();
    }

    static MockResponse json(int status, String body) {
        String type = status >= 400 ? "application/problem+json" : "application/json";
        return new MockResponse().setResponseCode(status).setHeader("Content-Type", type).setBody(body);
    }

    static MockResponse problem(int status, String type) {
        return json(status, "{\"type\": \"" + type + "\", \"title\": \"t\", \"status\": " + status
                + ", \"detail\": \"what to change\"}");
    }

    RecordedRequest take() throws InterruptedException {
        RecordedRequest r = api.takeRequest(5, TimeUnit.SECONDS);
        assertTrue(r != null, "no request reached the stand-in");
        return r;
    }

    @Test
    void sendsAnApiKeyAsABearerToken() throws Exception {
        api.enqueue(json(200, EXPORT));

        Export export = client(KEY).v1().exports().byId(EXPORT_ID).get();

        assertEquals("queued", export.getState());
        RecordedRequest r = take();
        assertEquals("GET", r.getMethod());
        assertEquals("/v1/exports/" + EXPORT_ID, r.getPath());
        assertEquals("Bearer " + KEY, r.getHeader("Authorization"));
    }

    @Test
    void sendsASourceTokenAsABearerToken() throws Exception {
        api.enqueue(json(200, "{\"reports\": []}"));

        client(SOURCE_TOKEN).v1().reports().get();

        assertEquals("Bearer " + SOURCE_TOKEN, take().getHeader("Authorization"));
    }

    @Test
    void refusesWhatIsNotAToken() {
        assertThrows(IllegalArgumentException.class, () -> Qloudpulse.builder("ghp_something"));
        assertThrows(IllegalArgumentException.class, () -> Qloudpulse.builder(""));
        assertThrows(NullPointerException.class, () -> Qloudpulse.builder(null));
    }

    @Test
    void refusesABaseUrlThatWouldSendTheTokenInTheClear() {
        Qloudpulse.Builder b = Qloudpulse.builder(KEY);
        assertThrows(IllegalArgumentException.class, () -> b.baseUrl("http://api.example.com"));
        assertThrows(IllegalArgumentException.class, () -> b.baseUrl("ftp://api.example.com"));
        assertThrows(IllegalArgumentException.class, () -> b.baseUrl("https://u:p@api.example.com"));
        b.baseUrl("https://api.example.com/");
        b.baseUrl("http://127.0.0.1:8080");
    }

    @Test
    void theTokenIsOnlyForTheBaseUrlsHost() {
        TokenProvider tokens = new TokenProvider(KEY, java.net.URI.create("https://api.qloudpulse.com"));
        assertEquals(KEY, tokens.getAuthorizationToken(java.net.URI.create("https://api.qloudpulse.com/v1/costs"), null));
        assertEquals("", tokens.getAuthorizationToken(java.net.URI.create("https://evil.example.com/v1/costs"), null));
        assertEquals("", tokens.getAuthorizationToken(java.net.URI.create("http://api.qloudpulse.com/v1/costs"), null));
    }

    @Test
    void aRedirectToAnotherHostDoesNotCarryTheToken() throws Exception {
        try (MockWebServer elsewhere = new MockWebServer()) {
            elsewhere.start();
            elsewhere.enqueue(new MockResponse().setResponseCode(200)
                    .setHeader("Content-Type", "application/gzip").setBody("file"));
            // Another host name for the stand-in: localhost and 127.0.0.1 are different hosts to the client.
            String other = elsewhere.url("/bucket/file.csv.gz").newBuilder().host("127.0.0.1").build().toString();
            api.enqueue(new MockResponse().setResponseCode(302).setHeader("Location", other));

            QloudpulseClient c = Qloudpulse.builder(KEY).baseUrl(api.url("/").newBuilder().host("localhost").build()
                    .toString()).sleeper(waits::add).build();
            try (InputStream file = c.v1().exports().byId(EXPORT_ID).file().get()) {
                assertArrayEquals("file".getBytes(), file.readAllBytes());
            }

            assertEquals("Bearer " + KEY, take().getHeader("Authorization"));
            RecordedRequest redirected = elsewhere.takeRequest(5, TimeUnit.SECONDS);
            assertEquals("/bucket/file.csv.gz", redirected.getPath());
            assertNull(redirected.getHeader("Authorization"));
        }
    }

    @Test
    void aDocumentedRefusalIsAProblem() {
        api.enqueue(problem(404, ProblemTypes.NO_SUCH_EXPORT));

        Problem p = assertThrows(Problem.class, () -> client(KEY).v1().exports().byId(EXPORT_ID).get());

        assertEquals(ProblemTypes.NO_SUCH_EXPORT, p.getType());
        assertEquals(404, p.getStatus());
        assertEquals(404, p.getResponseStatusCode());
        assertEquals("what to change", p.getDetail());
    }

    @Test
    void anUndocumentedStatusIsAProblemToo() {
        // GET /v1/exports/{id} documents 401, 403, 404 and 429; 500 and 503 are not among them.
        api.enqueue(problem(503, ProblemTypes.STORAGE_UNREACHABLE));

        Problem p = assertThrows(Problem.class, () -> client(KEY).v1().exports().byId(EXPORT_ID).get());

        assertEquals(ProblemTypes.STORAGE_UNREACHABLE, p.getType());
        assertEquals(503, p.getResponseStatusCode());
        assertEquals(1, api.getRequestCount(), "a 503 is not retried");
    }

    @Test
    void aRefusalWithoutAProblemBodyIsAProblemToo() {
        api.enqueue(new MockResponse().setResponseCode(502).setHeader("Content-Type", "text/html")
                .setBody("<html><body>Bad gateway</body></html>"));

        Problem p = assertThrows(Problem.class, () -> client(KEY).v1().exports().byId(EXPORT_ID).get());

        assertEquals("about:blank", p.getType());
        assertEquals(502, p.getStatus());
        assertEquals(502, p.getResponseStatusCode());
        assertTrue(p.getDetail().contains("Bad gateway"), p.getDetail());
    }

    @Test
    void anEmptyRefusalIsAProblemToo() {
        api.enqueue(new MockResponse().setResponseCode(500));

        Problem p = assertThrows(Problem.class, () -> client(KEY).v1().exports().byId(EXPORT_ID).get());

        assertEquals(500, p.getStatus());
        assertNull(p.getDetail());
    }

    @Test
    void a429IsRetriedAfterRetryAfter() throws Exception {
        api.enqueue(problem(429, ProblemTypes.RATE_LIMITED).setHeader("Retry-After", "7"));
        api.enqueue(problem(429, ProblemTypes.RATE_LIMITED).setHeader("Retry-After", "0"));
        api.enqueue(json(200, EXPORT));

        Export export = client(KEY).v1().exports().byId(EXPORT_ID).get();

        assertEquals("queued", export.getState());
        assertEquals(3, api.getRequestCount());
        assertEquals(List.of(Duration.ofSeconds(7), Duration.ZERO), waits);
        for (int i = 0; i < 3; i++) {
            assertEquals("Bearer " + KEY, take().getHeader("Authorization"));
        }
    }

    @Test
    void aPostIsRetriedWithItsBody() throws Exception {
        api.enqueue(problem(429, ProblemTypes.TOO_MANY_EVENTS).setHeader("Retry-After", "1"));
        api.enqueue(json(200, "{\"taken\": 1}"));

        Event event = new Event();
        event.setTitle("deploy");
        EventsRequestBuilder.EventsPostRequestBody body = new EventsRequestBuilder.EventsPostRequestBody();
        body.setEvent(event);
        client(SOURCE_TOKEN).v1().events().post(body);

        String first = take().getBody().readUtf8();
        String second = take().getBody().readUtf8();
        assertEquals(first, second);
        assertTrue(first.contains("deploy"), first);
    }

    @Test
    void a429IsThrownAfterTheSetNumberOfRetries() {
        for (int i = 0; i < 3; i++) {
            api.enqueue(problem(429, ProblemTypes.RATE_LIMITED).setHeader("Retry-After", "1"));
        }

        Problem p = assertThrows(Problem.class,
                () -> client(Qloudpulse.builder(KEY).maxRetries(2)).v1().exports().byId(EXPORT_ID).get());

        assertEquals(ProblemTypes.RATE_LIMITED, p.getType());
        assertEquals(429, p.getResponseStatusCode());
        assertEquals(3, api.getRequestCount());
        assertEquals(2, waits.size());
    }

    @Test
    void a429AskingForTooLongIsThrownAtOnce() {
        api.enqueue(problem(429, ProblemTypes.RATE_LIMITED).setHeader("Retry-After", "3600"));

        assertThrows(Problem.class, () -> client(Qloudpulse.builder(KEY).maxRetryWait(Duration.ofMinutes(1)))
                .v1().exports().byId(EXPORT_ID).get());

        assertEquals(1, api.getRequestCount());
        assertTrue(waits.isEmpty());
    }

    @Test
    void retryAfterIsSecondsOrADate() {
        java.time.Instant now = java.time.Instant.parse("2026-12-20T10:00:00Z");
        assertEquals(Duration.ofSeconds(30), RateLimitRetry.retryAfter("30", now));
        assertEquals(Duration.ofSeconds(90), RateLimitRetry.retryAfter("Sun, 20 Dec 2026 10:01:30 GMT", now));
        assertEquals(Duration.ZERO, RateLimitRetry.retryAfter("Sun, 20 Dec 2026 09:00:00 GMT", now));
        assertEquals(Duration.ofSeconds(1), RateLimitRetry.retryAfter(null, now));
        assertEquals(Duration.ofSeconds(1), RateLimitRetry.retryAfter("soon", now));
    }

    @Test
    void deprecationIsReportedOncePerJvm() {
        Logger jul = Logger.getLogger(DeprecationNotice.LOGGER_NAME);
        List<LogRecord> records = new ArrayList<>();
        Handler handler = new Handler() {
            @Override
            public void publish(LogRecord record) {
                records.add(record);
            }

            @Override
            public void flush() {}

            @Override
            public void close() {}
        };
        jul.addHandler(handler);
        try {
            api.enqueue(json(200, EXPORT).setHeader("Deprecation", "@1798761600")
                    .setHeader("Sunset", "Fri, 31 Dec 2027 00:00:00 GMT"));
            api.enqueue(json(200, EXPORT).setHeader("Sunset", "Fri, 31 Dec 2027 00:00:00 GMT"));
            api.enqueue(json(200, EXPORT));

            QloudpulseClient c = client(KEY);
            c.v1().exports().byId(EXPORT_ID).get();
            c.v1().exports().byId(EXPORT_ID).get();
            client(KEY).v1().exports().byId(EXPORT_ID).get();

            assertEquals(1, records.size());
            assertEquals(Level.WARNING, records.get(0).getLevel());
            String message = records.get(0).getMessage();
            assertTrue(message.contains("/v1/exports/" + EXPORT_ID), message);
            assertTrue(message.contains("@1798761600"), message);
            assertTrue(message.contains("Fri, 31 Dec 2027 00:00:00 GMT"), message);
        } finally {
            jul.removeHandler(handler);
        }
    }
}
