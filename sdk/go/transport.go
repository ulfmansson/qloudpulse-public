package qloudpulse

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"log/slog"
	"mime"
	"net/http"
	"strconv"
	"strings"
	"sync"
	"time"
)

// layerTransport sits under Kiota's middleware, next to the wire. It retries a 429, reports a Deprecation or Sunset
// header, and gives a refusal that has no JSON body one, so that Kiota reads it as a Problem.
type layerTransport struct {
	next       http.RoundTripper
	maxRetries int
	maxWait    time.Duration
	logger     *slog.Logger
	sleep      func(context.Context, time.Duration) error
}

// deprecationOnce reports the first Deprecation or Sunset header the process sees, from any client.
var deprecationOnce sync.Once

func (t *layerTransport) RoundTrip(req *http.Request) (*http.Response, error) {
	// Kiota sets a body without GetBody, so keep it to send again on a retry. /v1's bodies are small: the largest it
	// takes is a few megabytes of events or an estimate request.
	if t.maxRetries > 0 && req.Body != nil && req.Body != http.NoBody && req.GetBody == nil {
		body, err := io.ReadAll(req.Body)
		_ = req.Body.Close()
		if err != nil {
			return nil, err
		}
		req.GetBody = func() (io.ReadCloser, error) { return io.NopCloser(bytes.NewReader(body)), nil }
		req.Body, _ = req.GetBody()
	}

	for attempt := 0; ; attempt++ {
		resp, err := t.next.RoundTrip(req)
		if err != nil {
			return nil, err
		}
		t.reportDeprecation(req, resp)
		if resp.StatusCode != http.StatusTooManyRequests || attempt >= t.maxRetries {
			return asProblemResponse(resp)
		}
		wait, ok := retryAfter(resp.Header.Get("Retry-After"), time.Now(), attempt)
		if !ok || wait > t.maxWait {
			return asProblemResponse(resp)
		}
		if req.GetBody != nil {
			body, err := req.GetBody()
			if err != nil {
				return asProblemResponse(resp)
			}
			req = req.Clone(req.Context())
			req.Body = body
		}
		_, _ = io.Copy(io.Discard, io.LimitReader(resp.Body, 64<<10))
		_ = resp.Body.Close()
		t.logger.LogAttrs(req.Context(), slog.LevelInfo, "qloudpulse: rate limited, waiting before trying again",
			slog.String("method", req.Method), slog.String("path", req.URL.Path),
			slog.Duration("wait", wait), slog.Int("retry", attempt+1), slog.Int("of", t.maxRetries))
		if err := t.sleep(req.Context(), wait); err != nil {
			return nil, err
		}
	}
}

// retryAfter reads Retry-After as seconds or as an HTTP date. Without one it waits 1, 2, 4… seconds.
func retryAfter(value string, now time.Time, attempt int) (time.Duration, bool) {
	value = strings.TrimSpace(value)
	if value == "" {
		return time.Duration(1<<min(attempt, 6)) * time.Second, true
	}
	if secs, err := strconv.Atoi(value); err == nil {
		if secs < 0 {
			return 0, false
		}
		return time.Duration(secs) * time.Second, true
	}
	if at, err := http.ParseTime(value); err == nil {
		return max(at.Sub(now), 0), true
	}
	return 0, false
}

func (t *layerTransport) reportDeprecation(req *http.Request, resp *http.Response) {
	deprecation, sunset := resp.Header.Get("Deprecation"), resp.Header.Get("Sunset")
	if deprecation == "" && sunset == "" {
		return
	}
	deprecationOnce.Do(func() {
		attrs := []slog.Attr{slog.String("method", req.Method), slog.String("path", req.URL.Path)}
		if deprecation != "" {
			attrs = append(attrs, slog.String("deprecation", deprecation))
		}
		if sunset != "" {
			attrs = append(attrs, slog.String("sunset", sunset))
		}
		if link := resp.Header.Values("Link"); len(link) > 0 {
			attrs = append(attrs, slog.String("link", strings.Join(link, ", ")))
		}
		t.logger.LogAttrs(req.Context(), slog.LevelWarn,
			"qloudpulse: the API says this route is deprecated or will be removed; update the library or the call (reported once per process)",
			attrs...)
	})
}

// asProblemResponse gives a refusal whose body is not JSON, such as a proxy's HTML page or an empty 502, a problem
// body with its status, so that Kiota reads it as a Problem like any other refusal.
func asProblemResponse(resp *http.Response) (*http.Response, error) {
	if resp.StatusCode < 400 {
		return resp, nil
	}
	contentType := resp.Header.Get("Content-Type")
	if isJSON(contentType) {
		// A problem is small; one that is not is read up to 1 MiB, which is enough for Kiota to fail on it plainly.
		kept, err := io.ReadAll(io.LimitReader(resp.Body, 1<<20))
		_ = resp.Body.Close()
		if err != nil {
			return nil, err
		}
		if len(bytes.TrimSpace(kept)) > 0 {
			resp.Body = io.NopCloser(bytes.NewReader(kept))
			resp.ContentLength = int64(len(kept))
			return resp, nil
		}
		contentType = ""
	} else {
		_, _ = io.Copy(io.Discard, io.LimitReader(resp.Body, 64<<10))
		_ = resp.Body.Close()
	}
	detail := "The server answered with no body."
	if contentType != "" {
		detail = fmt.Sprintf("The server answered with %s, not a problem document.", contentType)
	}
	body, _ := json.Marshal(map[string]any{
		"type":   "about:blank",
		"status": resp.StatusCode,
		"title":  http.StatusText(resp.StatusCode),
		"detail": detail,
	})
	resp.Body = io.NopCloser(bytes.NewReader(body))
	resp.ContentLength = int64(len(body))
	resp.Header = resp.Header.Clone()
	resp.Header.Set("Content-Type", "application/problem+json")
	resp.Header.Del("Content-Encoding")
	resp.Header.Set("Content-Length", strconv.Itoa(len(body)))
	return resp, nil
}

func isJSON(contentType string) bool {
	mediaType, _, err := mime.ParseMediaType(contentType)
	if err != nil {
		return false
	}
	return mediaType == "application/json" || strings.HasSuffix(mediaType, "+json")
}
