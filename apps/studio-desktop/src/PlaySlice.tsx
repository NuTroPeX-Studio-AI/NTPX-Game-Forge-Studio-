import { useEffect, useReducer } from "react";
import {
  ANOMALY_POSITION,
  MAP_HEIGHT,
  MAP_WIDTH,
  MAX_MONAD_LOAD,
  WITNESS_OPENING,
  WITNESS_POSITION,
  createInitialGameState,
  reduceGameSlice
} from "./gameSlice.mjs";

function SliceMap({ state }: { state: ReturnType<typeof createInitialGameState> }) {
  const rows = [];

  for (let y = 0; y < MAP_HEIGHT; y += 1) {
    const cells = [];
    for (let x = 0; x < MAP_WIDTH; x += 1) {
      const hasPlayer = state.position.x === x && state.position.y === y;
      const hasWitness = WITNESS_POSITION.x === x && WITNESS_POSITION.y === y;
      const hasAnomaly = ANOMALY_POSITION.x === x && ANOMALY_POSITION.y === y;
      const anomalyVisible = hasAnomaly && state.phaseShifted;
      const cellLabel = [
        hasPlayer ? "Nema" : "",
        hasWitness ? "Continuity Witness" : "",
        anomalyVisible ? "revealed Archonic structure" : ""
      ].filter(Boolean).join(", ") || "district";

      cells.push(
        <div
          className={`scene-tile tile-${(x + y) % 4}`}
          key={`${x}-${y}`}
          role="gridcell"
          aria-label={cellLabel}
        >
          {hasAnomaly && !anomalyVisible && <span className="faint-signal" aria-hidden="true" />}
          {anomalyVisible && (
            <span className={`archonic-structure${state.anomalyInvestigated ? " investigated" : ""}`} aria-hidden="true">
              {state.anomalyInvestigated ? "✓" : "◇"}
            </span>
          )}
          {hasWitness && <span className="slice-character witness-token" aria-hidden="true">W</span>}
          {hasPlayer && <span className="slice-character nema-token" aria-hidden="true">N</span>}
        </div>
      );
    }
    rows.push(
      <div className="scene-row" role="row" key={y}>
        {cells}
      </div>
    );
  }

  return (
    <div
      className={`scene-map${state.phaseShifted ? " phase-active" : ""}`}
      role="grid"
      aria-label="Continuity District map. Move Nema through the district."
    >
      {rows}
    </div>
  );
}

export default function PlaySlice() {
  const [state, dispatch] = useReducer(reduceGameSlice, undefined, createInitialGameState);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      const key = event.key.toLowerCase();
      const movement: Record<string, [number, number]> = {
        arrowup: [0, -1],
        w: [0, -1],
        arrowdown: [0, 1],
        s: [0, 1],
        arrowleft: [-1, 0],
        a: [-1, 0],
        arrowright: [1, 0],
        d: [1, 0]
      };

      if (movement[key]) {
        event.preventDefault();
        const [dx, dy] = movement[key];
        dispatch({ type: "move", dx, dy });
      } else if (key === "e") {
        dispatch({ type: "phaseShift" });
      } else if (key === "enter" || key === " ") {
        event.preventDefault();
        dispatch({ type: "interact" });
      } else if (key === "t") {
        dispatch({ type: "talk" });
      } else if (key === "r") {
        dispatch({ type: "reset" });
      }
    }

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const loadPercent = (state.monadLoad / MAX_MONAD_LOAD) * 100;

  return (
    <section className="play-slice" aria-labelledby="slice-title">
      <div className="slice-heading">
        <div>
          <p className="eyebrow">SIGNAL BORN: FIRST THOUGHT <span>／</span> LOCAL PROTOTYPE</p>
          <h1 id="slice-title">The First Interruption</h1>
          <p className="slice-lede">Find the anomaly in Continuity District, reveal its hidden structure, and speak with the witness.</p>
        </div>
        <button className="quiet-button" onClick={() => dispatch({ type: "reset" })}>Restart <kbd>R</kbd></button>
      </div>

      <div className="slice-layout">
        <div className="scene-column">
          <div className="scene-frame">
            <div className="scene-toolbar">
              <span><span className="scene-light" /> CONTINUITY DISTRICT <span className="scene-divider">/</span> BLOCK A</span>
              <span className="scene-coordinate">NEMA · {state.phaseShifted ? "PHASE SHIFTED" : "ORDINARY"}</span>
            </div>
            <SliceMap state={state} />
            <div className="scene-caption">
              <span>{state.phaseShifted ? "A second geometry shimmers beneath the street." : "A quiet block. Something here does not belong."}</span>
              <span>W <b>move</b> · E <b>shift</b> · Enter <b>interact</b> · T <b>speak</b></span>
            </div>
          </div>
          <div className="slice-controls">
            <div className="dpad" aria-label="Movement controls">
              <span />
              <button aria-label="Move north" onClick={() => dispatch({ type: "move", dx: 0, dy: -1 })}>↑</button>
              <span />
              <button aria-label="Move west" onClick={() => dispatch({ type: "move", dx: -1, dy: 0 })}>←</button>
              <button aria-label="Move south" onClick={() => dispatch({ type: "move", dx: 0, dy: 1 })}>↓</button>
              <button aria-label="Move east" onClick={() => dispatch({ type: "move", dx: 1, dy: 0 })}>→</button>
            </div>
            <div className="action-controls">
              <button className={`action-button${state.phaseShifted ? " selected" : ""}`} onClick={() => dispatch({ type: "phaseShift" })}>
                {state.phaseShifted ? "Return to ordinary" : "Monad Phase Shift"} <kbd>E</kbd>
              </button>
              <button className="action-button" onClick={() => dispatch({ type: "interact" })}>Investigate <kbd>Enter</kbd></button>
              <button className="action-button" onClick={() => dispatch({ type: "talk" })}>Speak <kbd>T</kbd></button>
            </div>
          </div>
        </div>

        <aside className="slice-sidebar">
          <section className="slice-panel">
            <div className="panel-title-row"><h2>Monad Load</h2><span>{state.monadLoad} <i>/ {MAX_MONAD_LOAD}</i></span></div>
            <div className="load-track" role="meter" aria-label="Monad Load" aria-valuemin={0} aria-valuemax={MAX_MONAD_LOAD} aria-valuenow={state.monadLoad}>
              <span style={{ width: `${loadPercent}%` }} />
            </div>
            <p className="panel-hint">Prototype balance: each activation uses 1 Load. Final ability cost is not specified in GameSpec.</p>
          </section>

          <section className="slice-panel quest-panel">
            <p className="eyebrow">ACTIVE QUEST</p>
            <h2>The First Interruption</h2>
            <div className={`quest-step${state.anomalyInvestigated ? " step-done" : ""}`}>
              <span>{state.anomalyInvestigated ? "✓" : "01"}</span>
              <p>Investigate the anomaly.</p>
            </div>
            {state.anomalyInvestigated && <p className="quest-complete">Quest step complete</p>}
          </section>

          <section className="slice-panel witness-panel">
            <p className="eyebrow">CONTINUITY WITNESS</p>
            <p className="dialogue-line">{state.witnessHeard ? `“${WITNESS_OPENING}”` : "A figure watches from the far side of the block."}</p>
          </section>

          <p className="slice-message" role="status" aria-live="polite">{state.message}</p>
          <p className="prototype-disclaimer">Browser prototype only. State is temporary; no save, engine, microphone, process, or external tool is used.</p>
        </aside>
      </div>
    </section>
  );
}
