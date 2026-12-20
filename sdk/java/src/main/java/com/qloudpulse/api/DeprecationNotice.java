package com.qloudpulse.api;

import java.io.IOException;
import java.lang.System.Logger;
import java.lang.System.Logger.Level;
import java.util.concurrent.atomic.AtomicBoolean;
import okhttp3.Interceptor;
import okhttp3.Response;

/**
 * Reports the first {@code Deprecation} or {@code Sunset} header the API sends, once per JVM, at {@code WARNING} on the
 * {@code System.Logger} named {@code com.qloudpulse.api}: the route a program calls is going away, and the program's
 * owner should hear of it before it does.
 */
final class DeprecationNotice implements Interceptor {
    static final String LOGGER_NAME = "com.qloudpulse.api";
    private static final AtomicBoolean REPORTED = new AtomicBoolean();

    @Override
    public Response intercept(Chain chain) throws IOException {
        Response response = chain.proceed(chain.request());
        String deprecation = response.header("Deprecation");
        String sunset = response.header("Sunset");
        if ((deprecation != null || sunset != null) && REPORTED.compareAndSet(false, true)) {
            Logger logger = System.getLogger(LOGGER_NAME);
            logger.log(Level.WARNING, message(chain.request().method(), chain.request().url().encodedPath(),
                    deprecation, sunset));
        }
        return response;
    }

    static String message(String method, String path, String deprecation, String sunset) {
        StringBuilder m = new StringBuilder("qloudpulse API: ").append(method).append(' ').append(path);
        if (deprecation != null) {
            m.append(" is deprecated (Deprecation: ").append(deprecation).append(')');
        } else {
            m.append(" is going away");
        }
        if (sunset != null) {
            m.append(" and stops working at ").append(sunset);
        }
        m.append(". Update the qloudpulse-api library, or see https://qloudpulse.com/api-reference.html.")
                .append(" Reported once per JVM.");
        return m.toString();
    }

    /** For the tests: report the next one again. */
    static void resetForTests() {
        REPORTED.set(false);
    }
}
