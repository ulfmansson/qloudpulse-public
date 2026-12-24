package com.qloudpulse.api;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.qloudpulse.api.generated.QloudpulseClient;
import com.qloudpulse.api.generated.models.Event;
import com.qloudpulse.api.generated.models.EventType;
import com.qloudpulse.api.generated.models.Problem;
import com.qloudpulse.api.generated.models.Rows;
import com.qloudpulse.api.generated.v1.events.EventsRequestBuilder.EventsPostRequestBody;
import java.io.IOException;
import java.time.OffsetDateTime;
import java.util.concurrent.TimeUnit;
import okhttp3.mockwebserver.MockResponse;
import okhttp3.mockwebserver.MockWebServer;
import okhttp3.mockwebserver.RecordedRequest;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/** README.md's two examples, as written there but for the base URL, against a stand-in for the API. */
class ExamplesTest {
    MockWebServer api;

    @BeforeEach
    void start() throws IOException {
        api = new MockWebServer();
        api.start();
    }

    @AfterEach
    void stop() throws IOException {
        api.shutdown();
    }

    @Test
    void readsAReportWithAnApiKey() throws Exception {
        api.enqueue(new MockResponse().setHeader("Content-Type", "application/json").setBody("""
                {"report": "cost", "grain": "day", "dimensions": ["service"], "measures": [],
                 "rows": [{"dimensions": {"service": "AmazonEC2"}, "measures": {"cost": "12.5"}}], "truncated": false}
                """));
        api.enqueue(new MockResponse().setResponseCode(401).setHeader("Content-Type", "application/problem+json")
                .setBody("{\"type\": \"" + ProblemTypes.NOT_AN_API_KEY + "\", \"status\": 401, \"title\": \"Not an"
                        + " API key\", \"detail\": \"Rotated.\"}"));

        QloudpulseClient client = Qloudpulse.builder("qpk_example").baseUrl(api.url("/").toString()).build();
        Rows rows = client.v1().reports().byReport("aws-cost-by-source").get(request -> {
            request.queryParameters.from = OffsetDateTime.parse("2026-11-16T00:00:00Z");
            request.queryParameters.to = OffsetDateTime.parse("2026-11-18T00:00:00Z");
        });
        assertEquals("AmazonEC2", rows.getRows().get(0).getDimensions().getAdditionalData().get("service"));

        Problem p = assertThrows(Problem.class, () -> client.v1().reports().byReport("aws-cost-by-source").get(request -> {
            request.queryParameters.from = OffsetDateTime.parse("2026-11-16T00:00:00Z");
            request.queryParameters.to = OffsetDateTime.parse("2026-11-18T00:00:00Z");
        }));
        assertEquals(ProblemTypes.NOT_AN_API_KEY, p.getType());

        RecordedRequest r = api.takeRequest(5, TimeUnit.SECONDS);
        assertEquals("/v1/reports/aws-cost-by-source?from=2026-11-16T00%3A00%3A00Z&to=2026-11-18T00%3A00%3A00Z", r.getPath());
    }

    @Test
    void sendsAnEventWithASourceToken() throws Exception {
        api.enqueue(new MockResponse().setHeader("Content-Type", "application/json").setBody("{\"taken\": 1}"));

        var client = Qloudpulse.builder("qpev_example").baseUrl(api.url("/").toString()).build();
        Event event = new Event();
        event.setType(EventType.Deploy);
        event.setService("payments");
        event.setTitle("payments 1.42.0");
        EventsPostRequestBody body = new EventsPostRequestBody();
        body.setEvent(event);
        client.v1().events().post(body);

        RecordedRequest r = api.takeRequest(5, TimeUnit.SECONDS);
        assertEquals("POST", r.getMethod());
        assertEquals("/v1/events", r.getPath());
        assertEquals("Bearer qpev_example", r.getHeader("Authorization"));
        String sent = r.getBody().readUtf8();
        assertTrue(sent.contains("\"type\":\"deploy\"") && sent.contains("\"title\":\"payments 1.42.0\""), sent);
    }
}
