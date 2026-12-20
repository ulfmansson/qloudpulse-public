// A stand-in for fetch: answers each request with the next queued answer and records what was sent. No live API.
export interface Sent {
  url: string;
  method: string;
  headers: Headers;
  body: string | undefined;
}

export type Answer = Response | ((sent: Sent) => Response);

export function json(body: unknown, status = 200, headers: Record<string, string> = {}): Response {
  const contentType = status >= 400 ? "application/problem+json" : "application/json";
  return new Response(JSON.stringify(body), { status, headers: { "content-type": contentType, ...headers } });
}

export function stubFetch(...answers: Answer[]) {
  const sent: Sent[] = [];
  const fetch = async (input: string, init: RequestInit): Promise<Response> => {
    const body = init.body === undefined || init.body === null ? undefined : new TextDecoder().decode(init.body as ArrayBuffer | Uint8Array);
    const request: Sent = { url: input, method: init.method ?? "GET", headers: new Headers(init.headers), body };
    sent.push(request);
    const answer = answers.shift();
    if (answer === undefined) throw new Error(`stub: no answer left for ${request.method} ${input}`);
    return typeof answer === "function" ? answer(request) : answer;
  };
  return { fetch, sent };
}

export const API_KEY = "qpk_testco.k1.not-a-real-secret";
export const SOURCE_TOKEN = "qpev_testco.s1.not-a-real-secret";

/** A sleep that waits for nothing and records how long it was asked to wait. */
export function recordingSleep() {
  const waits: number[] = [];
  return { waits, sleep: async (ms: number) => void waits.push(ms) };
}
