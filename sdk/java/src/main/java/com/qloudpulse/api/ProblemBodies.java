package com.qloudpulse.api;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.Locale;
import okhttp3.Interceptor;
import okhttp3.MediaType;
import okhttp3.Response;
import okhttp3.ResponseBody;

/**
 * Gives a refusal that has no JSON body (a proxy's HTML page, an empty 502, an S3 error in XML) a problem body of its
 * own, {@code about:blank} with the status and the start of what was sent as {@code detail}, so that it is read as a
 * {@link com.qloudpulse.api.generated.models.Problem} like any other.
 */
final class ProblemBodies implements Interceptor {
    private static final MediaType PROBLEM_JSON = MediaType.get("application/problem+json");
    private static final int DETAIL_LIMIT = 500;

    @Override
    public Response intercept(Chain chain) throws IOException {
        Response response = chain.proceed(chain.request());
        if (response.code() < 400 || isJson(response)) {
            return response;
        }
        String detail;
        try (ResponseBody body = response.body()) {
            detail = body == null ? "" : body.source().readUtf8();
        } catch (IOException e) {
            detail = "";
        }
        detail = detail.strip();
        if (detail.length() > DETAIL_LIMIT) {
            detail = detail.substring(0, DETAIL_LIMIT) + "…";
        }
        String title = response.message().isBlank() ? "HTTP " + response.code() : response.message();
        StringBuilder json = new StringBuilder()
                .append("{\"type\":\"about:blank\",\"status\":").append(response.code())
                .append(",\"title\":").append(quote(title));
        if (!detail.isEmpty()) {
            json.append(",\"detail\":").append(quote(detail));
        }
        json.append('}');
        return response.newBuilder()
                .header("Content-Type", PROBLEM_JSON.toString())
                .body(ResponseBody.create(json.toString().getBytes(StandardCharsets.UTF_8), PROBLEM_JSON))
                .build();
    }

    private static boolean isJson(Response response) {
        String type = response.header("Content-Type");
        if (type == null) {
            return false;
        }
        String mime = type.split(";", 2)[0].strip().toLowerCase(Locale.ROOT);
        return mime.equals("application/json") || mime.endsWith("+json");
    }

    static String quote(String s) {
        StringBuilder out = new StringBuilder(s.length() + 2).append('"');
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"' -> out.append("\\\"");
                case '\\' -> out.append("\\\\");
                case '\n' -> out.append("\\n");
                case '\r' -> out.append("\\r");
                case '\t' -> out.append("\\t");
                default -> {
                    if (c < 0x20) {
                        out.append(String.format("\\u%04x", (int) c));
                    } else {
                        out.append(c);
                    }
                }
            }
        }
        return out.append('"').toString();
    }
}
