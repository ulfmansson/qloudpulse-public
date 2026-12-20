// The ProblemType constants are exactly the contract's components.x-problems.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { ProblemType } from "../src/index.js";

// Compiled to dist/test/, so the contract is four levels up: dist/test -> dist -> typescript -> sdk.
const contractPath = fileURLToPath(new URL("../../../contract/openapi.json", import.meta.url));

test("ProblemType lists every type in components.x-problems, by the camelCase of its name", () => {
  const contract = JSON.parse(readFileSync(contractPath, "utf8"));
  const problems = contract.components["x-problems"] as Record<string, { type: string }>;
  const expected = Object.fromEntries(
    Object.entries(problems).map(([name, p]) => [name.replace(/-([a-z])/g, (_, c: string) => c.toUpperCase()), p.type]),
  );
  assert.deepEqual({ ...ProblemType }, expected);
});
