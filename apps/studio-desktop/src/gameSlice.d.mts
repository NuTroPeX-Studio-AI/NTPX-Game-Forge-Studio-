export interface GameSliceState {
  position: { x: number; y: number };
  monadLoad: number;
  phaseShifted: boolean;
  anomalyInvestigated: boolean;
  witnessHeard: boolean;
  message: string;
}

export type GameSliceAction =
  | { type: "move"; dx: number; dy: number }
  | { type: "phaseShift" }
  | { type: "interact" }
  | { type: "talk" }
  | { type: "reset" };

export const MAP_WIDTH: number;
export const MAP_HEIGHT: number;
export const MAX_MONAD_LOAD: number;
export const PHASE_SHIFT_TEST_COST: number;
export const ANOMALY_POSITION: Readonly<{ x: number; y: number }>;
export const WITNESS_POSITION: Readonly<{ x: number; y: number }>;
export const WITNESS_OPENING: string;
export function createInitialGameState(): GameSliceState;
export function reduceGameSlice(state: GameSliceState, action: GameSliceAction): GameSliceState;
