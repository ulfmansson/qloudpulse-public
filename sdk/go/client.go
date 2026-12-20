// Package qloudpulse is the Go library for qloudpulse's public API, /v1.
//
// The calls themselves are generated from the API's contract by Microsoft Kiota, in the api package and its
// subpackages; this package is the thin layer on top. [New] takes a qpk_ API key or a qpev_ source token and a base
// URL, and gives a [Client] whose calls read the same way in every Kiota library:
//
//	client, err := qloudpulse.New(os.Getenv("QLOUDPULSE_API_KEY"))
//	exports, err := client.V1().Exports().Get(ctx, nil)
//
// On top of what Kiota does, the client sends the token only to the base URL's host, turns every refusal into a
// *models.Problem (also for a status the contract does not document), waits out a 429 as Retry-After says a set
// number of times, and reports a Deprecation or Sunset header once per process.
package qloudpulse

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"net/http"
	"net/url"
	"strings"
	"time"

	abs "github.com/microsoft/kiota-abstractions-go"
	absauth "github.com/microsoft/kiota-abstractions-go/authentication"
	absser "github.com/microsoft/kiota-abstractions-go/serialization"
	bundle "github.com/microsoft/kiota-bundle-go"
	khttp "github.com/microsoft/kiota-http-go"

	"github.com/qloudpulse/qloudpulse-public/sdk/go/api"
	"github.com/qloudpulse/qloudpulse-public/sdk/go/api/models"
	v1 "github.com/qloudpulse/qloudpulse-public/sdk/go/api/v1"
)

// DefaultBaseURL is the hosted qloudpulse API.
const DefaultBaseURL = "https://api.qloudpulse.com"

// DefaultMaxRetries is how many times a 429 is retried before it is returned.
const DefaultMaxRetries = 3

// Client is Kiota's generated client, made by [New] with the layer's behaviour around it. Its calls start at V1().
type Client struct {
	*api.QloudpulseClient
}

type config struct {
	baseURL    string
	maxRetries int
	maxWait    time.Duration
	logger     *slog.Logger
	transport  http.RoundTripper
	timeout    time.Duration
	sleep      func(context.Context, time.Duration) error
}

// Option changes how [New] makes a client.
type Option func(*config) error

// WithBaseURL sends the calls to another qloudpulse install than the hosted one, such as
// "https://qloudpulse.example.com". The token is sent to this URL's host and no other. It has to be https, unless the
// host is localhost or a loopback address.
func WithBaseURL(baseURL string) Option {
	return func(c *config) error { c.baseURL = baseURL; return nil }
}

// WithMaxRetries sets how many times a 429 is retried after the wait its Retry-After asks for, before the refusal is
// returned. 0 returns the first 429. The default is [DefaultMaxRetries].
func WithMaxRetries(n int) Option {
	return func(c *config) error {
		if n < 0 {
			return fmt.Errorf("qloudpulse: max retries %d is negative", n)
		}
		c.maxRetries = n
		return nil
	}
}

// WithMaxRetryWait sets the longest Retry-After the client waits out; a 429 asking for longer is returned at once.
// The default is two minutes.
func WithMaxRetryWait(d time.Duration) Option {
	return func(c *config) error { c.maxWait = d; return nil }
}

// WithLogger sets where the client reports a Deprecation or Sunset header and its retries. The default is
// slog.Default().
func WithLogger(logger *slog.Logger) Option {
	return func(c *config) error {
		if logger == nil {
			return errors.New("qloudpulse: logger is nil")
		}
		c.logger = logger
		return nil
	}
}

// WithTransport sends the requests through this RoundTripper instead of http.DefaultTransport, for a proxy or a test.
func WithTransport(rt http.RoundTripper) Option {
	return func(c *config) error {
		if rt == nil {
			return errors.New("qloudpulse: transport is nil")
		}
		c.transport = rt
		return nil
	}
}

// WithTimeout sets how long one call may take, retries included. The default is 100 seconds, Kiota's.
func WithTimeout(d time.Duration) Option {
	return func(c *config) error { c.timeout = d; return nil }
}

// New makes a client that calls the API with token: one of your company's qpk_ API keys, which reads, or a qpev_
// source token, which writes events and estimates. The token is sent as a bearer token to the base URL's host only,
// [DefaultBaseURL] unless [WithBaseURL] says otherwise.
func New(token string, opts ...Option) (*Client, error) {
	if !strings.HasPrefix(token, "qpk_") && !strings.HasPrefix(token, "qpev_") {
		return nil, errors.New("qloudpulse: the token is neither a qpk_ API key nor a qpev_ source token")
	}
	cfg := config{
		baseURL:    DefaultBaseURL,
		maxRetries: DefaultMaxRetries,
		maxWait:    2 * time.Minute,
		logger:     slog.Default(),
		transport:  http.DefaultTransport,
		timeout:    100 * time.Second,
		sleep:      sleepContext,
	}
	for _, opt := range opts {
		if err := opt(&cfg); err != nil {
			return nil, err
		}
	}
	return newClient(token, cfg)
}

func newClient(token string, cfg config) (*Client, error) {
	base, err := url.Parse(strings.TrimRight(cfg.baseURL, "/"))
	if err != nil {
		return nil, fmt.Errorf("qloudpulse: base URL: %w", err)
	}
	if base.Hostname() == "" || base.User != nil || base.RawQuery != "" || base.Fragment != "" {
		return nil, fmt.Errorf("qloudpulse: base URL %q is not a plain scheme://host[:port]", cfg.baseURL)
	}
	if base.Scheme != "https" && !(base.Scheme == "http" && isLoopback(base.Hostname())) {
		return nil, fmt.Errorf("qloudpulse: base URL %q is not https; the token is only sent over http to localhost", cfg.baseURL)
	}

	auth := absauth.NewBaseBearerTokenAuthenticationProvider(&staticToken{
		token: token,
		hosts: absauth.NewAllowedHostsValidator([]string{base.Hostname()}),
	})

	// Kiota's own middleware, less two handlers: its retry handler, since the layer retries a 429 itself and only a
	// 429; and its compression handler, which gzips request bodies, which the contract does not say /v1 takes. Its
	// redirect handler stays, and drops the Authorization header when a redirect leaves the origin.
	var middleware []khttp.Middleware
	for _, m := range khttp.GetDefaultMiddlewares() {
		switch m.(type) {
		case *khttp.RetryHandler, *khttp.CompressionHandler:
		default:
			middleware = append(middleware, m)
		}
	}
	httpClient := khttp.GetDefaultClient()
	httpClient.Timeout = cfg.timeout
	httpClient.Transport = khttp.NewCustomTransportWithParentTransport(&layerTransport{
		next:       cfg.transport,
		maxRetries: cfg.maxRetries,
		maxWait:    cfg.maxWait,
		logger:     cfg.logger,
		sleep:      cfg.sleep,
	}, middleware...)

	adapter, err := bundle.NewDefaultRequestAdapterWithParseNodeFactoryAndSerializationWriterFactoryAndHttpClient(auth, nil, nil, httpClient)
	if err != nil {
		return nil, fmt.Errorf("qloudpulse: %w", err)
	}
	adapter.SetBaseUrl(base.String())
	return &Client{QloudpulseClient: api.NewQloudpulseClient(&problemAdapter{adapter})}, nil
}

func isLoopback(host string) bool {
	return host == "localhost" || host == "127.0.0.1" || host == "::1"
}

func sleepContext(ctx context.Context, d time.Duration) error {
	t := time.NewTimer(d)
	defer t.Stop()
	select {
	case <-ctx.Done():
		return ctx.Err()
	case <-t.C:
		return nil
	}
}

// staticToken is Kiota's AccessTokenProvider for a token that does not change: it gives the token for a URL on an
// allowed host and nothing for any other, so Kiota sends no Authorization header there.
type staticToken struct {
	token string
	hosts absauth.AllowedHostsValidator
}

func (s *staticToken) GetAuthorizationToken(_ context.Context, uri *url.URL, _ map[string]any) (string, error) {
	if !s.hosts.IsUrlHostValid(uri) {
		return "", nil
	}
	if uri.Scheme != "https" && !isLoopback(uri.Hostname()) {
		return "", nil
	}
	return s.token, nil
}

func (s *staticToken) GetAllowedHostsValidator() *absauth.AllowedHostsValidator { return &s.hosts }

// problemAdapter is Kiota's request adapter with one change: every call also maps a status its operation does not
// document to models.Problem (Kiota's "XXX" key), so that every refusal is the same error. A status an operation
// documents keeps the error type the contract gives it.
type problemAdapter struct {
	*bundle.DefaultRequestAdapter
}

func withProblems(m abs.ErrorMappings) abs.ErrorMappings {
	out := abs.ErrorMappings{"XXX": models.CreateProblemFromDiscriminatorValue}
	for k, v := range m {
		out[k] = v
	}
	return out
}

func (a *problemAdapter) Send(ctx context.Context, ri *abs.RequestInformation, ctor absser.ParsableFactory, m abs.ErrorMappings) (absser.Parsable, error) {
	v, err := a.DefaultRequestAdapter.Send(ctx, ri, ctor, withProblems(m))
	return v, describe(err)
}

func (a *problemAdapter) SendEnum(ctx context.Context, ri *abs.RequestInformation, parser absser.EnumFactory, m abs.ErrorMappings) (any, error) {
	v, err := a.DefaultRequestAdapter.SendEnum(ctx, ri, parser, withProblems(m))
	return v, describe(err)
}

func (a *problemAdapter) SendCollection(ctx context.Context, ri *abs.RequestInformation, ctor absser.ParsableFactory, m abs.ErrorMappings) ([]absser.Parsable, error) {
	v, err := a.DefaultRequestAdapter.SendCollection(ctx, ri, ctor, withProblems(m))
	return v, describe(err)
}

func (a *problemAdapter) SendEnumCollection(ctx context.Context, ri *abs.RequestInformation, parser absser.EnumFactory, m abs.ErrorMappings) ([]any, error) {
	v, err := a.DefaultRequestAdapter.SendEnumCollection(ctx, ri, parser, withProblems(m))
	return v, describe(err)
}

func (a *problemAdapter) SendPrimitive(ctx context.Context, ri *abs.RequestInformation, typeName string, m abs.ErrorMappings) (any, error) {
	v, err := a.DefaultRequestAdapter.SendPrimitive(ctx, ri, typeName, withProblems(m))
	return v, describe(err)
}

func (a *problemAdapter) SendPrimitiveCollection(ctx context.Context, ri *abs.RequestInformation, typeName string, m abs.ErrorMappings) ([]any, error) {
	v, err := a.DefaultRequestAdapter.SendPrimitiveCollection(ctx, ri, typeName, withProblems(m))
	return v, describe(err)
}

func (a *problemAdapter) SendNoContent(ctx context.Context, ri *abs.RequestInformation, m abs.ErrorMappings) error {
	return describe(a.DefaultRequestAdapter.SendNoContent(ctx, ri, withProblems(m)))
}

// describe gives a refusal a message. Kiota's generated Problem says only "error status code received from the API"
// as an error; this says the status, the title and the detail, which says what to change.
func describe(err error) error {
	switch e := err.(type) {
	case *models.Problem:
		if e.Message == "" {
			e.Message = message(ProblemStatus(e), e.GetTitle(), e.GetDetail(), ProblemType(e))
		}
	case *v1.EventsIngested400Error:
		if e.Message == "" {
			status := e.ResponseStatusCode
			if s := e.GetStatus(); s != nil {
				status = int(*s)
			}
			typ := ""
			if t := e.GetTypeEscaped(); t != nil {
				typ = *t
			}
			e.Message = message(status, e.GetTitle(), e.GetDetail(), typ)
		}
	}
	return err
}

func message(status int, title, detail *string, typ string) string {
	var b strings.Builder
	fmt.Fprintf(&b, "qloudpulse: %d", status)
	if title != nil && *title != "" {
		b.WriteString(" " + *title)
	}
	if detail != nil && *detail != "" {
		b.WriteString(": " + *detail)
	}
	if typ != "" && typ != "about:blank" {
		b.WriteString(" (" + typ + ")")
	}
	return b.String()
}
