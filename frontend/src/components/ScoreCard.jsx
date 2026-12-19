import { useEffect, useState } from "react";
import { coreRequest } from "../api/coreClient";
import "../styles/ScoreCard.css";

/* The Score (founder 2026-12-18: "everybody gets a score throughout the
 * ecosystem... scores can go up and down"). Your number, your rank name,
 * every change with its reason, and the board. Nothing here pays anyone
 * yet: profit sharing waits on the founder's legal choice. */

function ago(unix) {
  const s = Math.max(0, Date.now() / 1000 - unix);
  if (s < 3600) return `${Math.max(1, Math.round(s / 60))}m ago`;
  if (s < 86400) return `${Math.round(s / 3600)}h ago`;
  return `${Math.round(s / 86400)}d ago`;
}

export default function ScoreCard() {
  const [mine, setMine] = useState(null);
  const [board, setBoard] = useState([]);
  const [signedOut, setSignedOut] = useState(false);

  useEffect(() => {
    coreRequest("/api/v1/score/me").then(setMine).catch(() => setSignedOut(true));
    coreRequest("/api/v1/score/board").then((json) => setBoard(json.board || [])).catch(() => setBoard([]));
  }, []);

  return (
    <section className="score-card" aria-label="Your Score">
      <header>
        <div>
          <span>THE SCORE</span>
          <h2>{mine ? <>{mine.total} <small>{mine.level}</small></> : signedOut ? "Sign in to see your Score" : "..."}</h2>
          <p>One number across all of Macksie. It rises when you make Macksie better: posting, being Risen, answering. It falls when the Round Table holds what you made. Every change is listed with its reason.</p>
        </div>
      </header>
      <div className="score-cols">
        <div>
          <h3>Your record</h3>
          {mine && mine.lines.length === 0 ? <p className="score-quiet">Nothing yet. Post on the Plaza to begin.</p> : null}
          <ul className="score-lines">
            {(mine ? mine.lines : []).slice(0, 30).map((line, i) => (
              <li key={`${line.at_unix}-${i}`}>
                <b className={line.points < 0 ? "down" : "up"}>{line.points > 0 ? `+${line.points}` : line.points}</b>
                <span>{line.words}</span>
                <small>{ago(line.at_unix)}</small>
              </li>
            ))}
          </ul>
        </div>
        <div>
          <h3>The board</h3>
          <ol className="score-board">
            {board.slice(0, 20).map((row) => (
              <li key={row.name}><span>{row.name.replace(/^troll:/, "")}</span><small>{row.level}</small><b>{row.total}</b></li>
            ))}
          </ol>
          <p className="score-quiet">Founding members and high Scores will share in what Macksie earns. How is still being decided, in the open.</p>
        </div>
      </div>
    </section>
  );
}
