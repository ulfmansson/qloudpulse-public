// The README's examples, compiled with the tests (never run) so that they keep type-checking as the library changes.
import { createClient, isProblemError, ProblemType } from "../src/index.js";

export async function readWithAnApiKey(): Promise<void> {
  const qp = createClient(process.env.QLOUDPULSE_API_KEY!); // qpk_...

  const list = await qp.v1.reports.get();
  for (const report of list?.reports ?? []) console.log(report.id, report.title);

  try {
    const rows = await qp.v1.reports.byReport("cost").get({
      queryParameters: { from: new Date("2026-11-01"), to: new Date("2026-12-01"), grain: "day", groupBy: ["service"] },
    });
    for (const row of rows?.rows ?? []) console.log(row.bucket, row.dimensions?.additionalData, row.measures?.additionalData);
  } catch (error) {
    if (isProblemError(error) && error.type === ProblemType.reportNotFound) {
      console.error("no such report:", error.detail);
    } else {
      throw error;
    }
  }
}

export async function sendWithASourceToken(): Promise<void> {
  const qp = createClient(process.env.QLOUDPULSE_SOURCE_TOKEN!); // qpev_...

  await qp.v1.events.post({
    title: "checkout v2.31.0",
    type: "release",
    service: "checkout",
    environment: "prod",
    version: "v2.31.0",
    at: new Date(),
  });
}

export function selfHosted() {
  return createClient(process.env.QLOUDPULSE_API_KEY!, { baseUrl: "https://qloudpulse.example.com", maxRetries: 5 });
}
