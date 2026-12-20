// The one constructor: a token, a base URL, and Kiota's generated client wired with the layer's handlers.
import {
  AllowedHostsValidator,
  BaseBearerTokenAuthenticationProvider,
  type AccessTokenProvider,
  type ErrorMappings,
  type ParsableFactory,
  type RequestAdapter,
  validateProtocol,
} from "@microsoft/kiota-abstractions";
import { DefaultRequestAdapter } from "@microsoft/kiota-bundle";
import {
  CustomFetchHandler,
  HeadersInspectionHandler,
  BodyInspectionHandler,
  HttpClient,
  ParametersNameDecodingHandler,
  RedirectHandler,
  UrlReplaceHandler,
  UserAgentHandler,
  type Middleware,
} from "@microsoft/kiota-http-fetchlibrary";
import { createQloudpulseClient, type QloudpulseClient } from "./generated/qloudpulseClient.js";
import { createProblemFromDiscriminatorValue, type Problem } from "./generated/models/index.js";
import { DeprecationHandler, HostGuardHandler, ProblemBodyHandler, RateLimitRetryHandler } from "./middleware.js";
import { ProblemError } from "./problems.js";

/** Where the hosted API answers. A self-hosted install gives its own. */
export const DEFAULT_BASE_URL = "https://api.qloudpulse.com";

export interface QloudpulseClientOptions {
  /** The API's origin, such as `https://api.qloudpulse.com` (the default) or a self-hosted install's own host. */
  baseUrl?: string;
  /** How many times a 429 is sent again, after its `Retry-After`, before it is raised. Default 3; 0 never retries. */
  maxRetries?: number;
  /** The longest `Retry-After` waited out, in seconds; a longer one is raised at once. Default 120. */
  maxRetryAfterSeconds?: number;
  /** The `fetch` to send requests with. Default: the global `fetch`. */
  fetch?: (input: string, init: RequestInit) => Promise<Response>;
  /** @internal How to wait before a retry; tests replace it. */
  sleep?: (ms: number) => Promise<void>;
}

const TOKEN = /^(qpk|qpev)_\S+$/;

class TokenProvider implements AccessTokenProvider {
  private readonly hosts: AllowedHostsValidator;
  constructor(private readonly token: string, host: string) {
    this.hosts = new AllowedHostsValidator(new Set([host]));
  }
  getAuthorizationToken = async (url?: string): Promise<string> => {
    if (!url || !this.hosts.isUrlHostValid(url)) return "";
    validateProtocol(url);
    return this.token;
  };
  getAllowedHostsValidator = (): AllowedHostsValidator => this.hosts;
}

function problemFactoryFor(mappings: ErrorMappings | undefined, status: number): ParsableFactory<Problem> | undefined {
  const factory =
    mappings?.[status] ??
    (status >= 400 && status < 500 ? mappings?._4XX : undefined) ??
    (status >= 500 && status < 600 ? mappings?._5XX : undefined) ??
    mappings?.XXX;
  return factory === createProblemFromDiscriminatorValue ? (factory as ParsableFactory<Problem>) : undefined;
}

type ErrorLike = Partial<Problem> & { responseStatusCode?: number; responseHeaders?: Record<string, string[]> };

/**
 * Kiota's adapter with every refusal raised as a ProblemError: the routes' documented statuses keep their mapping to
 * the generated Problem, an undocumented one is read as a Problem too (`XXX`), and what Kiota raises for either, a
 * plain object, becomes a ProblemError. Another documented error, such as `POST /v1/events`' `Ingested`, is left alone.
 */
class QloudpulseRequestAdapter extends DefaultRequestAdapter {
  constructor(...args: ConstructorParameters<typeof DefaultRequestAdapter>) {
    super(...args);
    const withProblem = (mappings: ErrorMappings | undefined): ErrorMappings => ({
      ...mappings,
      XXX: mappings?.XXX ?? createProblemFromDiscriminatorValue,
    });
    const asProblemError = (mappings: ErrorMappings) => (error: unknown): never => {
      if (error instanceof ProblemError || typeof error !== "object" || error === null) throw error;
      const e = error as ErrorLike;
      if (typeof e.responseStatusCode !== "number") throw error;
      if (!problemFactoryFor(mappings, e.responseStatusCode)) throw error;
      throw new ProblemError(e);
    };
    // Kiota's send methods are fields, not prototype methods, so they are wrapped here rather than overridden.
    const self = this as unknown as Record<string, unknown>;
    for (const name of ["send", "sendCollection", "sendCollectionOfPrimitive", "sendPrimitive", "sendNoResponseContent", "sendEnum", "sendCollectionOfEnum"]) {
      const original = self[name] as (info: unknown, ...rest: unknown[]) => Promise<unknown>;
      self[name] = (info: unknown, ...rest: unknown[]) => {
        const mappings = withProblem(rest[rest.length - 1] as ErrorMappings | undefined);
        const args = rest.length === 1 ? [mappings] : [...rest.slice(0, -1), mappings];
        return original(info, ...args).catch(asProblemError(mappings));
      };
    }
  }
}

/**
 * A client for qloudpulse's public API (`/v1`), with one of your company's tokens: an API key (`qpk_...`), which reads
 * reports, costs, connections and exports, or an event source's or member's token (`qpev_...`), which sends events and
 * estimates. The token is sent as `Authorization: Bearer` to the base URL's host and nowhere else, and only over
 * https (or to localhost).
 *
 * @example
 * const qp = createClient(process.env.QLOUDPULSE_API_KEY!);
 * const reports = await qp.v1.reports.get();
 */
export function createClient(token: string, options: QloudpulseClientOptions = {}): QloudpulseClient {
  if (typeof token !== "string" || !TOKEN.test(token)) {
    throw new TypeError("qloudpulse: the token has to be an API key (qpk_...) or an event source's or member's token (qpev_...)");
  }
  const baseUrl = new URL(options.baseUrl ?? DEFAULT_BASE_URL);
  if (baseUrl.username || baseUrl.password) throw new TypeError("qloudpulse: the base URL cannot hold a user name or password");
  if (baseUrl.search || baseUrl.hash) throw new TypeError("qloudpulse: the base URL cannot hold a query or a fragment");
  validateProtocol(baseUrl.href);
  const root = baseUrl.href.replace(/\/+$/, "");
  const host = baseUrl.hostname.toLowerCase();

  const maxRetries = options.maxRetries ?? 3;
  if (!Number.isInteger(maxRetries) || maxRetries < 0) throw new RangeError("qloudpulse: maxRetries has to be a whole number, 0 or more");
  const maxRetryAfterSeconds = options.maxRetryAfterSeconds ?? 120;
  if (!(maxRetryAfterSeconds >= 0)) throw new RangeError("qloudpulse: maxRetryAfterSeconds has to be 0 or more");

  const fetchImpl = options.fetch ?? ((input: string, init: RequestInit) => fetch(input, init));
  const sleep = options.sleep ?? ((ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms)));

  // Kiota's default pipeline (MiddlewareFactory.getDefaultMiddlewares) with its RetryHandler replaced by the layer's
  // 429 handler, and the layer's handlers around the call.
  const middlewares: Middleware[] = [
    new UrlReplaceHandler(),
    new ParametersNameDecodingHandler(),
    new UserAgentHandler(),
    new RedirectHandler(),
    new RateLimitRetryHandler({ maxRetries, maxWaitMs: maxRetryAfterSeconds * 1000, defaultWaitMs: 60_000, sleep }),
    new DeprecationHandler(),
    new ProblemBodyHandler(),
    new HeadersInspectionHandler(),
    new BodyInspectionHandler(),
    new HostGuardHandler(host),
    new CustomFetchHandler(fetchImpl),
  ];
  const auth = new BaseBearerTokenAuthenticationProvider(new TokenProvider(token, host));
  const adapter: RequestAdapter = new QloudpulseRequestAdapter(auth, undefined, undefined, new HttpClient(fetchImpl, ...middlewares));
  adapter.baseUrl = root;
  return createQloudpulseClient(adapter);
}
