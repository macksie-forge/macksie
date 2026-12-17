/* The designed empty state every room shares: Xu, the room's own
 * sentence, one calm line under it, and (optionally) one action.
 * Xu is the same mark as the shell's #xu-symbol, redrawn here because each framed room is its own
 * document and cannot reach the shell's symbol sheet. */
export function XuMark({ size = 56 }) {
  // UI v2 (2026-12-16): the same sleek mark as the shell's #xu-symbol.
  const upper = "M47 47 L44 24 Q42 12 30 13 L14 16 Q6 18 8 27 L14 41 Q17 47 25 48 Z";
  const lower = "M47 53 L28 56 Q20 57.5 19 65 L18.5 76 Q19 84 27 82.5 L35 79 Q42 75.5 44 67 Z";
  return (
    <svg className="xu-mark" width={size} height={size} viewBox="0 0 100 100" aria-hidden="true">
      <defs>
        <linearGradient id="xu-empty-up" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stopColor="#C9A8FF" /><stop offset="1" stopColor="#7B3FD0" /></linearGradient>
        <linearGradient id="xu-empty-low" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stopColor="#8C55DD" /><stop offset="1" stopColor="#4A1E86" /></linearGradient>
      </defs>
      <path fill="url(#xu-empty-up)" d={upper} />
      <path fill="url(#xu-empty-low)" d={lower} />
      <g transform="matrix(-1 0 0 1 100 0)">
        <path fill="url(#xu-empty-up)" d={upper} />
        <path fill="url(#xu-empty-low)" d={lower} />
      </g>
    </svg>
  );
}

export default function XuEmpty({ title, text, className = "", children }) {
  return (
    <div className={`xu-empty ${className}`.trim()} role="status">
      <XuMark />
      {title && <strong>{title}</strong>}
      {text && <p>{text}</p>}
      {children}
    </div>
  );
}
