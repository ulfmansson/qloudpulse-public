// The layer's handlers in Kiota's fetch pipeline. Each is a Kiota Middleware: it gets the request, calls `next`, and
// may look at or replace the response on the way back.
import type { RequestOption } from "@microsoft/kiota-abstractions";
import type { Middleware } from "@microsoft/kiota-http-fetchlibrary";
import { ABOUT_BLANK } from "./problems.js";

type Next = Middleware | undefined;

function forward(next: Next, url: string, init: RequestInit, options?: Record<string, RequestOption>): Promise<Response> {
  if (!next) throw new Error("qloudpulse: no handler after this one in the pipeline");
  return next.execute(url, init, options);
}

/**
 * Sends `Authorization` only to the host the client was made for. Kiota's bearer provider already leaves it off a
 * request to another host, but its redirect handler keeps the header when it follows a redirect, so this sits last,
 * just before `fetch`, and sees every request that leaves, redirected or not.
 */
export class HostGuardHandler implements Middleware {
  next: Middleware | undefined;
  constructor(private readonly host: string) {}

  execute(url: string, init: RequestInit, options?: Record<string, RequestOption>): Promise<Response> {
    let host: string | undefined;
    try {
      host = new URL(url).hostname.toLowerCase();
    } catch {
      host = undefined;
    }
    if (host !== this.host && init.headers) {
      const headers = new Headers(init.headers);
      headers.delete("authorization");
      init = { ...init, headers };
    }
    return forward(this.next, url, init, options);
  }
}

/** Parses `Retry-After`, seconds or an HTTP date, into milliseconds from `now`; undefined when absent or unreadable. */
export function retryAfterMs(value: string | null, now: number = Date.now()): number | undefined {
  if (value === null) return undefined;
  const trimmed = value.trim();
  if (/^\d+$/.test(trimmed)) return Number(trimmed) * 1000;
  const date = Date.parse(trimmed);
  if (Number.isNaN(date)) return undefined;
  return Math.max(0, date - now);
}

export interface RateLimitOptions {
  /** How many times a 429 is sent again before it is raised. */
  maxRetries: number;
  /** The longest wait taken; a `Retry-After` longer than this is raised at once rather than waited out. */
  maxWaitMs: number;
  /** The wait when a 429 carries no `Retry-After`: the contract's limits are counted in fixed minutes. */
  defaultWaitMs: number;
  sleep: (ms: number) => Promise<void>;
}

/**
 * A 429 waits out its `Retry-After` and is sent again, up to `maxRetries` times; the last 429 is then handed back and
 * raised as a refusal. Only 429: Kiota's own retry handler, which also resends 503 and 504, is left out of the
 * pipeline, since a 503 here (such as `storage-unreachable`) is a refusal to read, not a request to wait.
 */
export class RateLimitRetryHandler implements Middleware {
  next: Middleware | undefined;
  constructor(private readonly options: RateLimitOptions) {}

  async execute(url: string, init: RequestInit, options?: Record<string, RequestOption>): Promise<Response> {
    for (let attempt = 0; ; attempt++) {
      const response = await forward(this.next, url, init, options);
      if (response.status !== 429 || attempt >= this.options.maxRetries) return response;
      const wait = retryAfterMs(response.headers.get("retry-after")) ?? this.options.defaultWaitMs;
      if (wait > this.options.maxWaitMs) return response;
      await response.body?.cancel().catch(() => undefined);
      await this.options.sleep(wait);
    }
  }
}

let deprecationReported = false;

/** For tests only: forget that a deprecation was reported, so the next one is reported again. */
export function resetDeprecationReported(): void {
  deprecationReported = false;
}

/**
 * Reports a `Deprecation` or `Sunset` header once per process, as a Node `DeprecationWarning`
 * (`process.emitWarning`), or `console.warn` where there is no `process`. /v1 carries them for a year before
 * anything in it is taken away.
 */
export class DeprecationHandler implements Middleware {
  next: Middleware | undefined;

  async execute(url: string, init: RequestInit, options?: Record<string, RequestOption>): Promise<Response> {
    const response = await forward(this.next, url, init, options);
    if (!deprecationReported) {
      const deprecation = response.headers.get("deprecation");
      const sunset = response.headers.get("sunset");
      if (deprecation !== null || sunset !== null) {
        deprecationReported = true;
        const said = [deprecation !== null ? `Deprecation: ${deprecation}` : undefined, sunset !== null ? `Sunset: ${sunset}` : undefined]
          .filter((s) => s !== undefined)
          .join(", ");
        let path = url;
        try {
          path = new URL(url).pathname;
        } catch {
          // keep the URL as given
        }
        const message = `qloudpulse API: ${path} answered with ${said}. This version of the API is going away; see https://qloudpulse.com/api-reference.html and update @qloudpulse/api.`;
        if (typeof process !== "undefined" && typeof process.emitWarning === "function") {
          process.emitWarning(message, { type: "DeprecationWarning", code: "QLOUDPULSE_API_DEPRECATED" });
        } else {
          console.warn(message);
        }
      }
    }
    return response;
  }
}

function isJson(contentType: string | null): boolean {
  if (contentType === null) return false;
  const media = contentType.split(";")[0]!.trim().toLowerCase();
  return media === "application/json" || (media.startsWith("application/") && media.endsWith("+json"));
}

/**
 * Gives every 4xx or 5xx a body Kiota can read as a Problem. One with a JSON body is left as it came; one with none,
 * or with something else (a proxy's HTML page, plain text), gets problem details of its own: `about:blank` and the
 * status, RFC 9457's way of saying the status is all there is.
 */
export class ProblemBodyHandler implements Middleware {
  next: Middleware | undefined;

  async execute(url: string, init: RequestInit, options?: Record<string, RequestOption>): Promise<Response> {
    const response = await forward(this.next, url, init, options);
    if (response.status < 400 || isJson(response.headers.get("content-type"))) return response;
    await response.body?.cancel().catch(() => undefined);
    const headers = new Headers(response.headers);
    headers.set("content-type", "application/problem+json");
    headers.delete("content-length");
    headers.delete("content-encoding");
    const body: Record<string, unknown> = { type: ABOUT_BLANK, status: response.status };
    if (response.statusText) body.title = response.statusText;
    return new Response(JSON.stringify(body), { status: response.status, statusText: response.statusText, headers });
  }
}
