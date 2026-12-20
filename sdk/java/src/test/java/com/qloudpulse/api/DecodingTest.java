package com.qloudpulse.api;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.microsoft.kiota.serialization.JsonParseNodeFactory;
import com.microsoft.kiota.serialization.Parsable;
import com.microsoft.kiota.serialization.ParsableFactory;
import com.qloudpulse.api.generated.models.AllocationDaily;
import com.qloudpulse.api.generated.models.Export;
import com.qloudpulse.api.generated.models.Problem;
import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;
import java.time.LocalDate;
import java.util.UUID;
import org.junit.jupiter.api.Test;

/** Answers the library has to survive, as the contract allows /v1 to send them: decoded by the generated models. */
class DecodingTest {
    static <T extends Parsable> T decode(String json, ParsableFactory<T> factory) {
        return new JsonParseNodeFactory()
                .getParseNode("application/json", new ByteArrayInputStream(json.getBytes(StandardCharsets.UTF_8)))
                .getObjectValue(factory);
    }

    @Test
    void anExportWithNullFieldsAFieldItDoesNotKnowAndNewValues() {
        Export export = decode("""
                {"id": "0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30", "kind": "parquet", "from": "2026-01", "to": "2026-10",
                 "state": "archived", "reason": null, "requestedAt": "2026-11-17T09:12:03Z", "startedAt": null,
                 "finishedAt": null, "expiresAt": "2026-11-24T09:12:03Z", "fileName": null, "sizeBytes": null,
                 "file": null, "checksum": {"sha256": "abc"}}
                """, Export::createFromDiscriminatorValue);

        assertEquals(UUID.fromString("0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30"), export.getId());
        // x-extensible-enum fields are strings: a value added later is kept as it was sent.
        assertEquals("parquet", export.getKind());
        assertEquals("archived", export.getState());
        assertNull(export.getReason());
        assertNull(export.getStartedAt());
        assertNull(export.getFinishedAt());
        assertNull(export.getFileName());
        assertNull(export.getSizeBytes());
        assertNull(export.getFile());
        assertEquals(2026, export.getExpiresAt().getYear());
        // A field it does not know is kept, not dropped and not a failure.
        assertTrue(export.getAdditionalData().containsKey("checksum"));
    }

    @Test
    void anExportOverTwoGiB() {
        Export export = decode("""
                {"id": "0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30", "kind": "focus", "from": "2026-01", "to": "2026-10",
                 "state": "ready", "requestedAt": "2026-11-17T09:12:03Z", "expiresAt": "2026-11-24T09:12:03Z",
                 "sizeBytes": 5368709120}
                """, Export::createFromDiscriminatorValue);

        // sizeBytes is int64 in the contract: an export over 2 GiB is read whole.
        assertEquals(5_368_709_120L, export.getSizeBytes());
    }

    @Test
    void allocationDailyWithBillStatusNullAndANewValue() {
        AllocationDaily daily = decode("""
                {"key": "team", "value": "payments", "from": "2026-11-01", "to": "2026-11-03", "currency": "USD",
                 "days": [
                   {"day": "2026-11-01", "direct": "10.5", "shared": "1.25", "total": "11.75", "billStatus": null},
                   {"day": "2026-11-02", "direct": "9", "shared": "1", "total": "10", "billStatus": "corrected"}
                 ]}
                """, AllocationDaily::createFromDiscriminatorValue);

        assertEquals("team", daily.getKey());
        assertEquals(2, daily.getDays().size());
        assertEquals(LocalDate.parse("2026-11-01"), daily.getDays().get(0).getDay());
        assertNull(daily.getDays().get(0).getBillStatus());
        assertEquals("corrected", daily.getDays().get(1).getBillStatus());
        // Amounts are decimal strings, never rounded.
        assertEquals("11.75", daily.getDays().get(0).getTotal());
    }

    @Test
    void aProblemWithANewType() {
        Problem problem = decode("""
                {"type": "https://qloudpulse.com/api-reference.html#problem-something-new", "title": "Something new",
                 "status": 409, "detail": "What to change.", "retryIn": 3}
                """, Problem::createFromDiscriminatorValue);

        assertEquals("https://qloudpulse.com/api-reference.html#problem-something-new", problem.getType());
        assertFalse(ProblemTypes.ALL.contains(problem.getType()));
        assertEquals(409, problem.getStatus());
        assertEquals("What to change.", problem.getDetail());
        assertTrue(problem.getAdditionalData().containsKey("retryIn"));
    }

    @Test
    void theProblemTypesAreTheContracts() {
        assertEquals("https://qloudpulse.com/api-reference.html#problem-not-an-api-key", ProblemTypes.NOT_AN_API_KEY);
        assertEquals("https://qloudpulse.com/api-reference.html#problem-rate-limited", ProblemTypes.RATE_LIMITED);
        assertTrue(ProblemTypes.ALL.contains(ProblemTypes.NO_SUCH_EXPORT));
    }
}
