package com.qloudpulse.api;

import com.microsoft.kiota.authentication.AccessTokenProvider;
import com.microsoft.kiota.authentication.AllowedHostsValidator;
import java.net.InetAddress;
import java.net.URI;
import java.net.UnknownHostException;
import java.util.Locale;
import java.util.Map;

/**
 * Gives Kiota's bearer provider the token for the base URL's host, over https (or plain http to a loopback base URL),
 * and nothing for any other URL. Kiota's RedirectHandler drops the Authorization header when a redirect leaves the host,
 * as for an export's file.
 */
final class TokenProvider implements AccessTokenProvider {
    private final String token;
    private final String scheme;
    private final AllowedHostsValidator hosts;

    TokenProvider(String token, URI baseUrl) {
        this.token = token;
        this.scheme = baseUrl.getScheme().toLowerCase(Locale.ROOT);
        this.hosts = new AllowedHostsValidator(baseUrl.getHost());
    }

    @Override
    public String getAuthorizationToken(URI uri, Map<String, Object> additionalAuthenticationContext) {
        if (uri == null || uri.getScheme() == null || !hosts.isUrlHostValid(uri)) {
            return "";
        }
        String requested = uri.getScheme().toLowerCase(Locale.ROOT);
        if (!(requested.equals("https") || (requested.equals(scheme) && isLoopback(uri.getHost())))) {
            return "";
        }
        return token;
    }

    @Override
    public AllowedHostsValidator getAllowedHostsValidator() {
        return hosts;
    }

    static boolean isLoopback(String host) {
        if (host == null) {
            return false;
        }
        String h = host.toLowerCase(Locale.ROOT);
        if (h.equals("localhost")) {
            return true;
        }
        // Only literal addresses: a name is not looked up.
        if (!(h.matches("[0-9.]+") || h.startsWith("["))) {
            return false;
        }
        try {
            return InetAddress.getByName(h.replace("[", "").replace("]", "")).isLoopbackAddress();
        } catch (UnknownHostException e) {
            return false;
        }
    }
}
