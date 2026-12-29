export const MAP_WIDTH = 7;
export const MAP_HEIGHT = 5;
export const MAX_MONAD_LOAD = 100;
export const PHASE_SHIFT_TEST_COST = 1;
export const ANOMALY_POSITION = Object.freeze({ x: 4, y: 2 });
export const WITNESS_POSITION = Object.freeze({ x: 6, y: 2 });
export const WITNESS_OPENING = "You saw it too, didn't you?";

export function createInitialGameState() {
  return {
    position: { x: 1, y: 2 },
    monadLoad: MAX_MONAD_LOAD,
    phaseShifted: false,
    anomalyInvestigated: false,
    witnessHeard: false,
    message: "Move Nema to the anomaly, then phase shift and interact."
  };
}

function isNear(position, target) {
  return Math.abs(position.x - target.x) + Math.abs(position.y - target.y) <= 1;
}

export function reduceGameSlice(state, action) {
  switch (action.type) {
    case "move": {
      const position = {
        x: Math.max(0, Math.min(MAP_WIDTH - 1, state.position.x + action.dx)),
        y: Math.max(0, Math.min(MAP_HEIGHT - 1, state.position.y + action.dy))
      };
      return position.x === state.position.x && position.y === state.position.y
        ? state
        : { ...state, position, message: "" };
    }
    case "phaseShift":
      if (state.phaseShifted) {
        return { ...state, phaseShifted: false, message: "Returned to the ordinary district." };
      }
      if (state.monadLoad < PHASE_SHIFT_TEST_COST) {
        return { ...state, message: "Not enough Monad Load to phase shift." };
      }
      return {
        ...state,
        monadLoad: state.monadLoad - PHASE_SHIFT_TEST_COST,
        phaseShifted: true,
        message: "Phase Shift active. Hidden Archonic structures are visible."
      };
    case "interact":
      if (state.anomalyInvestigated) {
        return { ...state, message: "The anomaly is already recorded in your journal." };
      }
      if (!state.phaseShifted) {
        return { ...state, message: "The anomaly is concealed. Activate Phase Shift to investigate." };
      }
      if (!isNear(state.position, ANOMALY_POSITION)) {
        return { ...state, message: "Move within a step of the anomaly to investigate it." };
      }
      return {
        ...state,
        anomalyInvestigated: true,
        message: "The Archonic structure is recorded. Quest step complete: Investigate the anomaly."
      };
    case "talk":
      if (!isNear(state.position, WITNESS_POSITION)) {
        return { ...state, message: "Move within a step of the Continuity Witness to speak." };
      }
      return {
        ...state,
        witnessHeard: true,
        message: WITNESS_OPENING
      };
    case "reset":
      return createInitialGameState();
    default:
      return state;
  }
}
