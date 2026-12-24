package com.qloudpulse.api;

import java.io.IOException;
import java.io.InterruptedIOException;
import java.time.Duration;
import java.time.Instant;
import java.time.ZonedDateTime;
import java.time.format.DateTimeFormatter;
import java.time.format.DateTimeParseException;
import okhttp3.Interceptor;
import okhttp3.Request;
import okhttp3.Response;

/**
 * Retries a 429 after the wait its {@code Retry-After} asks for (seconds or an HTTP date; one second when it says
 * nothing), up to a set number of times, then hands the last 429 on to be thrown as a Problem. A wait longer than the
 * most it will wait is not waited: that 429 is thrown at once. Nothing but a 429 is retried, so a POST is never sent
 * twice after the server may have taken it.
 */
final class RateLimitRetry implements Interceptor {
    /** How a retry waits; the tests record the waits instead. */
    interface Sleeper {
        Sleeper THREAD = d -> Thread.sleep(d.toMillis());

        void sleep(Duration duration) throws InterruptedException;
    }

    private static final Duration DEFAULT_WAIT = Duration.ofSeconds(1);

    private final int maxRetries;
    private final Duration maxWait;
    private final Sleeper sleeper;

    RateLimitRetry(int maxRetries, Duration maxWait, Sleeper sleeper) {
        this.maxRetries = maxRetries;
        this.maxWait = maxWait;
        this.sleeper = sleeper;
    }

    @Override
    public Response intercept(Chain chain) throws IOException {
        Request request = chain.request();
        Response response = chain.proceed(request);
        for (int retry = 0; response.code() == 429 && retry < maxRetries; retry++) {
            if (request.body() != null && request.body().isOneShot()) {
                return response;
            }
            Duration wait = retryAfter(response.header("Retry-After"), Instant.now());
            if (wait.compareTo(maxWait) > 0) {
                return response;
            }
            response.close();
            try {
                sleeper.sleep(wait);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                throw new InterruptedIOException("interrupted while waiting out a 429");
            }
            response = chain.proceed(request);
        }
        return response;
    }

    /** The wait a {@code Retry-After} value asks for: delay-seconds or an HTTP date, never negative. */
    static Duration retryAfter(String value, Instant now) {
        if (value == null || value.isBlank()) {
            return DEFAULT_WAIT;
        }
        String v = value.strip();
        if (v.chars().allMatch(Character::isDigit)) {
            try {
                return Duration.ofSeconds(Long.parseLong(v));
            } catch (NumberFormatException e) {
                return Duration.ofSeconds(Long.MAX_VALUE / 1_000_000_000L);
            }
        }
        try {
            Instant at = ZonedDateTime.parse(v, DateTimeFormatter.RFC_1123_DATE_TIME).toInstant();
            Duration d = Duration.between(now, at);
            return d.isNegative() ? Duration.ZERO : d;
        } catch (DateTimeParseException e) {
            return DEFAULT_WAIT;
        }
    }
}
