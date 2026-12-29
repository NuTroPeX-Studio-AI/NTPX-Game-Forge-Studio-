import { useState } from "react";
import phases from "./roadmap.json";
import PlaySlice from "./PlaySlice";

const verifiedPhases = phases.filter((phase) => phase.status === "verified").length;
const nextPhase = phases.find((phase) => phase.status === "next");

function Overview() {
  return (
    <>
      <section className="hero" id="home">
        <p className="eyebrow">STUDIO OVERVIEW <span>／</span> BUILD B000028</p>
        <h1>Make the next world worth exploring.</h1>
        <p className="lede">
          A governed, engine-neutral foundation for building games. Core project
          intent lives in a versioned GameSpec; tools and execution remain
          explicitly controlled.
        </p>
        <div className="status-line">
          <span className="status-dot" aria-hidden="true" />
          <span><strong>Phase 06 verified</strong> · {nextPhase?.title} is next</span>
        </div>
      </section>

      <section className="summary-grid" aria-label="Studio status">
        <article className="summary-card">
          <span className="label">Latest verified build</span>
          <strong className="summary-value">B000028</strong>
          <span className="summary-detail">M06 · Code Intelligence</span>
        </article>
        <article className="summary-card">
          <span className="label">Foundation</span>
          <strong className="summary-value">{verifiedPhases} <span>/ {phases.length}</span></strong>
          <span className="summary-detail">phases verified</span>
        </article>
        <article className="summary-card next-card">
          <span className="label">Up next</span>
          <strong className="summary-value">{nextPhase?.title}</strong>
          <span className="summary-detail">Phase {String(nextPhase?.number).padStart(2, "0")}</span>
        </article>
      </section>

      <section className="project-card" aria-labelledby="project-title">
        <div className="project-copy">
          <p className="eyebrow">REFERENCE PROJECT</p>
          <h2 id="project-title">Signal Born: First Thought</h2>
          <p>
            Explore a local browser prototype based on the GameSpec reference:
            Nema, the Monad Phase Shift ability, and the first interruption quest.
          </p>
          <span className="project-note">Prototype only · no Unreal build or persistent saves</span>
        </div>
        <div className="project-meta">
          <div><span className="label">Engine target</span><strong>Unreal</strong></div>
          <div><span className="label">Platform</span><strong>Windows</strong></div>
          <div><span className="label">Current slice</span><strong>Browser prototype</strong></div>
        </div>
      </section>

      <section className="roadmap" aria-labelledby="roadmap-title">
        <div className="section-heading">
          <div>
            <p className="eyebrow">DELIVERY PLAN</p>
            <h2 id="roadmap-title">Roadmap</h2>
          </div>
          <span className="roadmap-count">{phases.length} phases</span>
        </div>
        <ol>
          {phases.map((phase) => (
            <li key={phase.number} className={`phase phase-${phase.status}`}>
              <span className="phase-number">{String(phase.number).padStart(2, "0")}</span>
              <span className="phase-title">{phase.title}</span>
              <span className={`phase-status status-${phase.status}`}>
                {phase.status === "next" ? "Next" : phase.status}
              </span>
            </li>
          ))}
        </ol>
      </section>
      <footer>Protected actions remain human-gated. GameSpec validity is not execution authority.</footer>
    </>
  );
}

export default function App() {
  const [view, setView] = useState<"overview" | "play">("overview");

  return (
    <main className="shell">
      <header className="topbar">
        <a className="brand" href="#home" onClick={() => setView("overview")} aria-label="NTPX GameForge home">
          <span className="brand-mark">N</span>
          <span>NTPX <strong>GAMEFORGE</strong></span>
        </a>
        <nav className="topbar-nav" aria-label="Studio views">
          <button className={view === "overview" ? "nav-button selected" : "nav-button"} aria-pressed={view === "overview"} onClick={() => setView("overview")}>Overview</button>
          <button className={view === "play" ? "nav-button selected" : "nav-button"} aria-pressed={view === "play"} onClick={() => setView("play")}>Play slice</button>
        </nav>
        <span className="product-tag">OFFLINE-FIRST GAME STUDIO</span>
      </header>
      {view === "play" ? <PlaySlice /> : <Overview />}
    </main>
  );
}
