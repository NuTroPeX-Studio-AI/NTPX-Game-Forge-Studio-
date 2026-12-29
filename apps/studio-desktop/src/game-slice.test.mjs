import assert from "node:assert/strict";
import test from "node:test";
import {
  MAX_MONAD_LOAD,
  PHASE_SHIFT_TEST_COST,
  WITNESS_OPENING,
  createInitialGameState,
  reduceGameSlice
} from "./gameSlice.mjs";

const move = (state, dx, dy) => reduceGameSlice(state, { type: "move", dx, dy });

test("movement stays inside the prototype district", () => {
  let state = createInitialGameState();
  for (let i = 0; i < 10; i += 1) state = move(state, 0, -1);
  assert.equal(state.position.y, 0);
  for (let i = 0; i < 10; i += 1) state = move(state, -1, 0);
  assert.equal(state.position.x, 0);
});

test("phase shift reveals the hidden layer and charges only when activated", () => {
  let state = createInitialGameState();
  assert.equal(state.monadLoad, MAX_MONAD_LOAD);
  state = reduceGameSlice(state, { type: "phaseShift" });
  assert.equal(state.phaseShifted, true);
  assert.equal(state.monadLoad, MAX_MONAD_LOAD - PHASE_SHIFT_TEST_COST);
  state = reduceGameSlice(state, { type: "phaseShift" });
  assert.equal(state.phaseShifted, false);
  assert.equal(state.monadLoad, MAX_MONAD_LOAD - PHASE_SHIFT_TEST_COST);
});

test("quest investigation requires phase shift and proximity", () => {
  let state = createInitialGameState();
  state = move(state, 1, 0);
  state = move(state, 1, 0);
  state = reduceGameSlice(state, { type: "interact" });
  assert.equal(state.anomalyInvestigated, false);

  state = reduceGameSlice(state, { type: "phaseShift" });
  state = reduceGameSlice(state, { type: "interact" });
  assert.equal(state.anomalyInvestigated, true);
  assert.match(state.message, /Quest step complete/);
});

test("witness dialogue is available only nearby and uses the reference line", () => {
  let state = createInitialGameState();
  state = reduceGameSlice(state, { type: "talk" });
  assert.equal(state.witnessHeard, false);
  for (let i = 0; i < 4; i += 1) state = move(state, 1, 0);
  state = reduceGameSlice(state, { type: "talk" });
  assert.equal(state.witnessHeard, true);
  assert.equal(state.message, WITNESS_OPENING);
});
