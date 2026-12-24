// Refusals: the `type` URIs of the contract's `components.x-problems`, and the one error every refusal becomes.
// Hand-written; test/problems.test.ts fails when these constants and sdk/contract/openapi.json disagree.
import type { Problem } from "./generated/models/index.js";

const base = "https://qloudpulse.com/api-reference.html#problem-";

/**
 * The `type` of each refusal the contract lists in `components.x-problems`. Tell refusals apart by `type`, never by
 * `title` or `detail`; a type not listed here may come later, so handle one you do not know by its `status`.
 */
export const ProblemType = {
  notAnApiKey: `${base}not-an-api-key`,
  rateLimited: `${base}rate-limited`,
  notASourceToken: `${base}not-a-source-token`,
  tooLarge: `${base}too-large`,
  tooManyEvents: `${base}too-many-events`,
  eventsRefused: `${base}events-refused`,
  notACatalogueQuestion: `${base}not-a-catalogue-question`,
  updateTheClient: `${base}update-the-client`,
  notAnEstimateRequest: `${base}not-an-estimate-request`,
  tooManyEstimates: `${base}too-many-estimates`,
  notYourToken: `${base}not-your-token`,
  adminsOnly: `${base}admins-only`,
  notTakingBundles: `${base}not-taking-bundles`,
  notThisSource: `${base}not-this-source`,
  alreadyDelivered: `${base}already-delivered`,
  bundleTooLarge: `${base}bundle-too-large`,
  notABundle: `${base}not-a-bundle`,
  bundleRefused: `${base}bundle-refused`,
  notHandedOn: `${base}not-handed-on`,
  membersUnavailable: `${base}members-unavailable`,
  notAnExport: `${base}not-an-export`,
  noSuchExport: `${base}no-such-export`,
  exportBusy: `${base}export-busy`,
  exportNotReady: `${base}export-not-ready`,
  wholeCompanyOnly: `${base}whole-company-only`,
  notOneCompany: `${base}not-one-company`,
  aiAppSignInOff: `${base}ai-app-sign-in-off`,
  singleSignOnRequired: `${base}single-sign-on-required`,
  signInNotChecked: `${base}sign-in-not-checked`,
  invalidReportQuery: `${base}invalid-report-query`,
  reportNotFound: `${base}report-not-found`,
  scopeTooWide: `${base}scope-too-wide`,
  unsupportedReportFormat: `${base}unsupported-report-format`,
  invalidReportDefinition: `${base}invalid-report-definition`,
  storageUnreachable: `${base}storage-unreachable`,
  archiveBusy: `${base}archive-busy`,
  noSuchMonth: `${base}no-such-month`,
  invalidWindow: `${base}invalid-window`,
  noSuchTagKey: `${base}no-such-tag-key`,
  notInYourScope: `${base}not-in-your-scope`,
  statementTooLarge: `${base}statement-too-large`,
  connectionsNotKeptHere: `${base}connections-not-kept-here`,
  connectionsUnavailable: `${base}connections-unavailable`,
  noSuchConnection: `${base}no-such-connection`,
  invalidRequest: `${base}invalid-request`,
  noSuchRoute: `${base}no-such-route`,
  methodNotAllowed: `${base}method-not-allowed`,
  notAcceptable: `${base}not-acceptable`,
  unsupportedMediaType: `${base}unsupported-media-type`,
} as const;

export type ProblemType = (typeof ProblemType)[keyof typeof ProblemType];

/** RFC 9457's `type` for a refusal that carries no problem details of its own, such as a proxy's 502 page. */
export const ABOUT_BLANK = "about:blank";

/**
 * A refusal: every answer with a 4xx or 5xx status that the client raises, documented for the route or not. It is the
 * generated `Problem` (type, title, status, detail, instance, reasons, additionalData) as a real `Error`, with
 * Kiota's `responseStatusCode` and `responseHeaders`. A body that is not problem details, such as a load balancer's
 * HTML page, becomes `type` `about:blank` with the HTTP status.
 *
 * `POST /v1/events` answers its own 400 with the events it refused (the generated `Ingested`), not a Problem: that is
 * raised as Kiota gives it.
 */
export class ProblemError extends Error implements Problem {
  override name = "ProblemError";
  type?: string | null;
  title?: string | null;
  status?: number | null;
  detail?: string | null;
  instance?: string | null;
  reasons?: string[] | null;
  additionalData?: Record<string, unknown>;
  responseStatusCode: number;
  responseHeaders: Record<string, string[]>;

  constructor(problem: Partial<Problem> & { responseStatusCode?: number; responseHeaders?: Record<string, string[]> }) {
    const status = problem.status ?? problem.responseStatusCode;
    const type = problem.type ?? ABOUT_BLANK;
    super([status, problem.title ?? undefined, problem.detail ?? undefined, `(${type})`].filter((s) => s !== undefined).join(" "));
    this.type = type;
    this.title = problem.title;
    this.status = status;
    this.detail = problem.detail;
    this.instance = problem.instance;
    this.reasons = problem.reasons;
    this.additionalData = problem.additionalData ?? {};
    this.responseStatusCode = problem.responseStatusCode ?? status ?? 0;
    this.responseHeaders = problem.responseHeaders ?? {};
  }
}

/** Whether an error the client raised is a refusal. */
export function isProblemError(error: unknown): error is ProblemError {
  return error instanceof ProblemError;
}
