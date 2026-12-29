import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const phases = JSON.parse(readFileSync(new URL("./roadmap.json", import.meta.url), "utf8"));

test("roadmap preserves the verified foundation and next phase boundary", () => {
  assert.equal(phases.length, 18);
  assert.deepEqual(phases.map(({ number }) => number), Array.from({ length: 18 }, (_, i) => i + 1));
  assert.deepEqual(
    phases.map(({ status }) => status),
    [...Array(6).fill("verified"), "next", ...Array(11).fill("planned")]
  );
  assert.equal(phases[6].title, "Agent Zero Execution");
});
