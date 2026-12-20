package qloudpulse

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/google/uuid"

	"github.com/qloudpulse/qloudpulse-public/sdk/go/api/models"
	v1 "github.com/qloudpulse/qloudpulse-public/sdk/go/api/v1"
)

// Made-up tokens: the shape of a key and of a source token, and nothing else.
const (
	testKey   = "qpk_acme.key1.not-a-real-secret"
	testToken = "qpev_acme.src1.not-a-real-secret"
)

// stub answers each request with the next of its answers, the last one again once they run out, and keeps what it
// was sent.
type stub struct {
	mu       sync.Mutex
	answers  []func(*http.Request) *http.Response
	requests []*http.Request
	bodies   []string
}

func (s *stub) RoundTrip(req *http.Request) (*http.Response, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	body := ""
	if req.Body != nil {
		b, _ := io.ReadAll(req.Body)
		body = string(b)
	}
	s.requests = append(s.requests, req)
	s.bodies = append(s.bodies, body)
	answer := s.answers[min(len(s.requests)-1, len(s.answers)-1)]
	resp := answer(req)
	resp.Request = req
	return resp, nil
}

func (s *stub) count() int {
	s.mu.Lock()
	defer s.mu.Unlock()
	return len(s.requests)
}

func answer(status int, contentType, body string, headers ...string) func(*http.Request) *http.Response {
	return func(*http.Request) *http.Response {
		h := http.Header{}
		if contentType != "" {
			h.Set("Content-Type", contentType)
		}
		for i := 0; i+1 < len(headers); i += 2 {
			h.Add(headers[i], headers[i+1])
		}
		return &http.Response{
			StatusCode:    status,
			Status:        http.StatusText(status),
			Header:        h,
			Body:          io.NopCloser(strings.NewReader(body)),
			ContentLength: int64(len(body)),
			Proto:         "HTTP/1.1", ProtoMajor: 1, ProtoMinor: 1,
		}
	}
}

const exportsJSON = `{"exports": []}`

const exportJSON = `{"id": "0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30", "kind": "focus", "from": "2026-01", "to": "2026-10",
  "state": "queued", "requestedAt": "2026-11-17T09:12:03Z", "expiresAt": "2026-11-24T09:12:03Z"}`

type sleeps struct {
	mu    sync.Mutex
	waits []time.Duration
}

func (s *sleeps) sleep(_ context.Context, d time.Duration) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.waits = append(s.waits, d)
	return nil
}

// testClient is New with the stub as transport, its sleeps recorded instead of slept, and a logger into buf.
func testClient(t *testing.T, token string, rt http.RoundTripper, mut func(*config)) (*Client, *sleeps, *bytes.Buffer) {
	t.Helper()
	var buf bytes.Buffer
	sl := &sleeps{}
	cfg := config{
		baseURL:    DefaultBaseURL,
		maxRetries: DefaultMaxRetries,
		maxWait:    2 * time.Minute,
		logger:     slog.New(slog.NewTextHandler(&buf, nil)),
		transport:  rt,
		timeout:    10 * time.Second,
		sleep:      sl.sleep,
	}
	if mut != nil {
		mut(&cfg)
	}
	c, err := newClient(token, cfg)
	if err != nil {
		t.Fatalf("newClient: %v", err)
	}
	return c, sl, &buf
}

func TestNewRefusesWhatIsNotAToken(t *testing.T) {
	for _, token := range []string{"", "Bearer qpk_x", "qp_view", "sk_live_x"} {
		if _, err := New(token); err == nil {
			t.Errorf("New(%q) took it", token)
		}
	}
	for _, token := range []string{testKey, testToken} {
		if _, err := New(token); err != nil {
			t.Errorf("New(%q): %v", token, err)
		}
	}
}

func TestNewRefusesABaseURLTheTokenShouldNotGoTo(t *testing.T) {
	for _, base := range []string{
		"http://api.qloudpulse.com",
		"https://u:p@api.qloudpulse.com",
		"https://api.qloudpulse.com?x=1",
		"api.qloudpulse.com",
		"://",
	} {
		if _, err := New(testKey, WithBaseURL(base)); err == nil {
			t.Errorf("WithBaseURL(%q) taken", base)
		}
	}
	for _, base := range []string{"https://qloudpulse.example.com/", "http://localhost:8080", "http://127.0.0.1:1"} {
		if _, err := New(testKey, WithBaseURL(base)); err != nil {
			t.Errorf("WithBaseURL(%q): %v", base, err)
		}
	}
}

func TestTheTokenGoesToTheBaseURLsHost(t *testing.T) {
	var got string
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		got = r.Header.Get("Authorization")
		if r.URL.Path != "/v1/exports" {
			t.Errorf("path = %s", r.URL.Path)
		}
		w.Header().Set("Content-Type", "application/json")
		_, _ = io.WriteString(w, exportsJSON)
	}))
	defer srv.Close()

	c, err := New(testKey, WithBaseURL(srv.URL))
	if err != nil {
		t.Fatal(err)
	}
	if _, err := c.V1().Exports().Get(context.Background(), nil); err != nil {
		t.Fatal(err)
	}
	if got != "Bearer "+testKey {
		t.Errorf("Authorization = %q", got)
	}
}

func TestTheTokenGoesToNoOtherHost(t *testing.T) {
	s := &stub{answers: []func(*http.Request) *http.Response{answer(200, "application/json", exportsJSON)}}
	c, _, _ := testClient(t, testToken, s, nil)

	other := c.V1().Exports().WithUrl("https://elsewhere.example.com/v1/exports")
	if _, err := other.Get(context.Background(), nil); err != nil {
		t.Fatal(err)
	}
	if h := s.requests[0].Header.Get("Authorization"); h != "" {
		t.Errorf("sent Authorization %q to %s", h, s.requests[0].URL.Host)
	}
}

func TestARedirectToAnotherHostLosesTheToken(t *testing.T) {
	s := &stub{answers: []func(*http.Request) *http.Response{
		answer(307, "", "", "Location", "https://elsewhere.example.com/v1/exports"),
		answer(200, "application/json", exportsJSON),
	}}
	c, _, _ := testClient(t, testKey, s, nil)
	if _, err := c.V1().Exports().Get(context.Background(), nil); err != nil {
		t.Fatal(err)
	}
	if s.count() != 2 {
		t.Fatalf("requests = %d, want the redirect followed", s.count())
	}
	if h := s.requests[0].Header.Get("Authorization"); h != "Bearer "+testKey {
		t.Errorf("first request's Authorization = %q", h)
	}
	if h := s.requests[1].Header.Get("Authorization"); h != "" {
		t.Errorf("Authorization %q followed the redirect to %s", h, s.requests[1].URL.Host)
	}
}

func TestADocumentedRefusalIsAProblem(t *testing.T) {
	s := &stub{answers: []func(*http.Request) *http.Response{answer(404, "application/problem+json",
		`{"type": "https://qloudpulse.com/api-reference.html#problem-no-such-export", "status": 404,
		  "title": "No such export", "detail": "No export has this id."}`)}}
	c, _, _ := testClient(t, testKey, s, nil)

	_, err := c.V1().Exports().ById(uuid.MustParse("0b6f3c1e-8d2a-4c57-9e11-5a7d2f4b9c30")).Get(context.Background(), nil)
	p, ok := AsProblem(err)
	if !ok {
		t.Fatalf("err = %T %v, want a *models.Problem", err, err)
	}
	if ProblemType(p) != ProblemNoSuchExport || ProblemStatus(p) != 404 || p.ResponseStatusCode != 404 {
		t.Errorf("problem = %q %d %d", ProblemType(p), ProblemStatus(p), p.ResponseStatusCode)
	}
	want := "qloudpulse: 404 No such export: No export has this id. (" + ProblemNoSuchExport + ")"
	if err.Error() != want {
		t.Errorf("err.Error() = %q, want %q", err.Error(), want)
	}
}

func TestAnUndocumentedStatusIsAProblemToo(t *testing.T) {
	cases := []struct {
		name   string
		answer func(*http.Request) *http.Response
		status int
		typ    string
	}{
		{"a problem body", answer(418, "application/problem+json",
			`{"type": "https://qloudpulse.com/api-reference.html#problem-teapot", "status": 418, "title": "Teapot"}`),
			418, "https://qloudpulse.com/api-reference.html#problem-teapot"},
		{"a proxy's HTML page", answer(502, "text/html", "<html>Bad gateway</html>"), 502, "about:blank"},
		{"no body", answer(503, "", ""), 503, "about:blank"},
		{"an empty JSON body", answer(500, "application/json", ""), 500, "about:blank"},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			s := &stub{answers: []func(*http.Request) *http.Response{tc.answer}}
			c, _, _ := testClient(t, testKey, s, nil)
			_, err := c.V1().Exports().Get(context.Background(), nil)
			var p *models.Problem
			if !errors.As(err, &p) {
				t.Fatalf("err = %T %v, want a *models.Problem", err, err)
			}
			if !strings.HasPrefix(err.Error(), fmt.Sprintf("qloudpulse: %d ", tc.status)) {
				t.Errorf("err.Error() = %q", err.Error())
			}
			if ProblemStatus(p) != tc.status || p.ResponseStatusCode != tc.status || ProblemType(p) != tc.typ {
				t.Errorf("problem = %q %d %d, want %q %d", ProblemType(p), ProblemStatus(p), p.ResponseStatusCode, tc.typ, tc.status)
			}
		})
	}
}

func TestA429IsRetriedAfterRetryAfter(t *testing.T) {
	limited := answer(429, "application/problem+json",
		`{"type": "https://qloudpulse.com/api-reference.html#problem-rate-limited", "status": 429, "title": "Too many requests"}`,
		"Retry-After", "7")
	s := &stub{answers: []func(*http.Request) *http.Response{limited, limited, answer(201, "application/json", exportJSON)}}
	c, sl, log := testClient(t, testKey, s, nil)

	body := v1.NewExportsPostRequestBody()
	from, to := "2026-01", "2026-10"
	body.SetFrom(&from)
	body.SetTo(&to)
	e, err := c.V1().Exports().Post(context.Background(), body, nil)
	if err != nil {
		t.Fatal(err)
	}
	if deref(e.GetState()) != "queued" {
		t.Errorf("state = %q", deref(e.GetState()))
	}
	if s.count() != 3 {
		t.Errorf("requests = %d, want 3", s.count())
	}
	if len(sl.waits) != 2 || sl.waits[0] != 7*time.Second || sl.waits[1] != 7*time.Second {
		t.Errorf("waits = %v, want 7s twice", sl.waits)
	}
	for i, b := range s.bodies {
		if b != s.bodies[0] || !strings.Contains(b, `"from":"2026-01"`) {
			t.Errorf("request %d sent body %q, want the first's %q", i, b, s.bodies[0])
		}
	}
	if !strings.Contains(log.String(), "rate limited") {
		t.Errorf("retries not logged: %s", log)
	}
}

func TestA429IsReturnedAfterTheLastRetry(t *testing.T) {
	s := &stub{answers: []func(*http.Request) *http.Response{answer(429, "application/problem+json",
		`{"type": "https://qloudpulse.com/api-reference.html#problem-rate-limited", "status": 429, "title": "Too many requests"}`,
		"Retry-After", "1")}}
	c, sl, _ := testClient(t, testKey, s, func(c *config) { c.maxRetries = 2 })

	_, err := c.V1().Exports().Get(context.Background(), nil)
	p, ok := AsProblem(err)
	if !ok || ProblemType(p) != ProblemRateLimited {
		t.Fatalf("err = %v, want the rate-limited problem", err)
	}
	if s.count() != 3 || len(sl.waits) != 2 {
		t.Errorf("requests = %d and waits = %d, want 3 and 2", s.count(), len(sl.waits))
	}
}

func TestA429IsNotRetriedPastTheLongestWait(t *testing.T) {
	s := &stub{answers: []func(*http.Request) *http.Response{answer(429, "application/problem+json",
		`{"type": "https://qloudpulse.com/api-reference.html#problem-rate-limited", "status": 429}`, "Retry-After", "3600")}}
	c, sl, _ := testClient(t, testKey, s, nil)
	if _, err := c.V1().Exports().Get(context.Background(), nil); err == nil {
		t.Fatal("no error")
	}
	if s.count() != 1 || len(sl.waits) != 0 {
		t.Errorf("requests = %d and waits = %d, want 1 and 0", s.count(), len(sl.waits))
	}
}

func TestNoRetriesWhenTurnedOff(t *testing.T) {
	s := &stub{answers: []func(*http.Request) *http.Response{answer(429, "application/problem+json",
		`{"type": "https://qloudpulse.com/api-reference.html#problem-rate-limited", "status": 429}`, "Retry-After", "1")}}
	c, _, _ := testClient(t, testKey, s, func(c *config) { c.maxRetries = 0 })
	if _, err := c.V1().Exports().Get(context.Background(), nil); err == nil {
		t.Fatal("no error")
	}
	if s.count() != 1 {
		t.Errorf("requests = %d, want 1", s.count())
	}
}

func TestOnlyA429IsRetried(t *testing.T) {
	s := &stub{answers: []func(*http.Request) *http.Response{answer(503, "application/problem+json",
		`{"type": "about:blank", "status": 503}`, "Retry-After", "1")}}
	c, _, _ := testClient(t, testKey, s, nil)
	if _, err := c.V1().Exports().Get(context.Background(), nil); err == nil {
		t.Fatal("no error")
	}
	if s.count() != 1 {
		t.Errorf("requests = %d, want 1: the layer retries a 429 only", s.count())
	}
}

func TestRetryAfter(t *testing.T) {
	now := time.Date(2026, 12, 20, 10, 0, 0, 0, time.UTC)
	for _, tc := range []struct {
		value   string
		attempt int
		want    time.Duration
		ok      bool
	}{
		{"30", 0, 30 * time.Second, true},
		{" 0 ", 0, 0, true},
		{"Sun, 20 Dec 2026 10:00:12 GMT", 0, 12 * time.Second, true},
		{"Sun, 20 Dec 2026 09:00:00 GMT", 0, 0, true},
		{"", 0, time.Second, true},
		{"", 2, 4 * time.Second, true},
		{"-1", 0, 0, false},
		{"soon", 0, 0, false},
	} {
		got, ok := retryAfter(tc.value, now, tc.attempt)
		if got != tc.want || ok != tc.ok {
			t.Errorf("retryAfter(%q, %d) = %v %v, want %v %v", tc.value, tc.attempt, got, ok, tc.want, tc.ok)
		}
	}
}

func TestDeprecationIsReportedOncePerProcess(t *testing.T) {
	deprecationOnce = sync.Once{}
	t.Cleanup(func() { deprecationOnce = sync.Once{} })

	s := &stub{answers: []func(*http.Request) *http.Response{answer(200, "application/json", exportsJSON,
		"Deprecation", "@1798761600", "Sunset", "Fri, 01 Jan 2027 00:00:00 GMT",
		"Link", `<https://qloudpulse.com/api-reference.html#v2>; rel="successor-version"`)}}
	c, _, log := testClient(t, testKey, s, nil)
	other, _, otherLog := testClient(t, testKey, s, nil)
	for range 3 {
		if _, err := c.V1().Exports().Get(context.Background(), nil); err != nil {
			t.Fatal(err)
		}
		if _, err := other.V1().Exports().Get(context.Background(), nil); err != nil {
			t.Fatal(err)
		}
	}
	all := log.String() + otherLog.String()
	if n := strings.Count(all, "level=WARN"); n != 1 {
		t.Fatalf("warnings = %d, want 1:\n%s", n, all)
	}
	for _, want := range []string{"deprecation=@1798761600", `sunset="Fri, 01 Jan 2027 00:00:00 GMT"`, "path=/v1/exports", "successor-version"} {
		if !strings.Contains(all, want) {
			t.Errorf("warning lacks %s:\n%s", want, all)
		}
	}
}

func TestProblemTypesAreTheContractsAnchors(t *testing.T) {
	if len(problemTypes) == 0 {
		t.Fatal("no problem types")
	}
	for key, typ := range problemTypes {
		if typ != "https://qloudpulse.com/api-reference.html#problem-"+key {
			t.Errorf("%s = %q", key, typ)
		}
	}
	if ProblemNotAnAPIKey != "https://qloudpulse.com/api-reference.html#problem-not-an-api-key" {
		t.Errorf("ProblemNotAnAPIKey = %q", ProblemNotAnAPIKey)
	}
}

func TestRefusedEventsKeepTheirOwnType(t *testing.T) {
	s := &stub{answers: []func(*http.Request) *http.Response{answer(400, "application/problem+json",
		`{"type": "https://qloudpulse.com/api-reference.html#problem-events-refused", "status": 400,
		  "title": "Refused: nothing was taken", "detail": "1 of 1 events refused.",
		  "problems": [{"index": 0, "reasons": ["title is empty"]}]}`)}}
	c, _, _ := testClient(t, testToken, s, nil)

	event := models.NewEvent()
	title := ""
	event.SetTitle(&title)
	body := v1.NewEventsPostRequestBody()
	body.SetEvent(event)
	_, err := c.V1().Events().Post(context.Background(), body, nil)
	var refused *v1.EventsIngested400Error
	if !errors.As(err, &refused) {
		t.Fatalf("err = %T %v, want *v1.EventsIngested400Error", err, err)
	}
	if len(refused.GetProblems()) != 1 {
		t.Errorf("problems = %d, want 1", len(refused.GetProblems()))
	}
	if !strings.Contains(err.Error(), "1 of 1 events refused.") || !strings.Contains(err.Error(), ProblemEventsRefused) {
		t.Errorf("err.Error() = %q", err.Error())
	}
}
