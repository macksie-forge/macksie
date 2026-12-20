/* Ivy's few small marks. The butterfly is an outline in the one purple and
 * stands only on loading, empty states and the upload bar's leading edge
 * (Maxwell, 2026-12-20). The wax seal marks a private clip; the coin is Tip. */

// Xu's wing shapes (components/XuEmpty.jsx), drawn as a thin outline.
const UPPER = "M47 47 L44 24 Q42 12 30 13 L14 16 Q6 18 8 27 L14 41 Q17 47 25 48 Z";
const LOWER = "M47 53 L28 56 Q20 57.5 19 65 L18.5 76 Q19 84 27 82.5 L35 79 Q42 75.5 44 67 Z";

export function Butterfly({ size = 20, className = "" }) {
  return (
    <svg className={`ivy-butterfly ${className}`.trim()} width={size} height={size} viewBox="0 0 100 100" aria-hidden="true" focusable="false">
      <g fill="none" stroke="currentColor" strokeWidth="5" strokeLinejoin="round">
        <path d={UPPER} /><path d={LOWER} />
        <g transform="matrix(-1 0 0 1 100 0)"><path d={UPPER} /><path d={LOWER} /></g>
      </g>
    </svg>
  );
}

export function Coin({ size = 20 }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" strokeWidth="1.8">
      <circle cx="12" cy="12" r="9" />
      <circle cx="12" cy="12" r="5.5" strokeWidth="1.2" />
    </svg>
  );
}

/** The small purple wax seal on a private clip. */
export function WaxSeal({ size = 22, label = "Only me" }) {
  const scallop = Array.from({ length: 12 }, (_, i) => {
    const a = (i / 12) * Math.PI * 2;
    return `${12 + Math.cos(a) * 9.2},${12 + Math.sin(a) * 9.2}`;
  });
  return (
    <svg className="ivy-seal" width={size} height={size} viewBox="0 0 24 24" role="img" aria-label={label}>
      <title>{label}</title>
      {scallop.map((point) => {
        const [cx, cy] = point.split(",");
        return <circle key={point} cx={cx} cy={cy} r="2.6" fill="currentColor" />;
      })}
      <circle cx="12" cy="12" r="8.6" fill="currentColor" />
      <circle cx="12" cy="12" r="5.6" fill="none" stroke="var(--on-accent)" strokeOpacity=".45" strokeWidth=".9" />
      <path d="M12 9.2a1.5 1.5 0 0 1 .7 2.83L13.3 15h-2.6l.6-2.97A1.5 1.5 0 0 1 12 9.2Z" fill="var(--on-accent)" fillOpacity=".8" />
    </svg>
  );
}

/** A quiet "loading" line with the butterfly, fading gently. */
export function IvyLoading({ text = "Loading" }) {
  return (
    <p className="ivy-loading" role="status"><Butterfly size={22} /> <span>{text}</span></p>
  );
}
