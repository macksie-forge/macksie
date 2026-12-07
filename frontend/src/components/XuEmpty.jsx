/* The designed empty state every room shares: Xu, the room's own
 * sentence, one calm line under it, and (optionally) one action.
 * Xu is the same drawing as the shell's #xu-symbol — brass only on
 * the butterfly — redrawn here because each framed room is its own
 * document and cannot reach the shell's symbol sheet. */
export function XuMark({ size = 56 }) {
  return (
    <svg className="xu-mark" width={size} height={size} viewBox="0 0 100 100" aria-hidden="true">
      <g fill="#9A7B24" stroke="#6F560F" strokeWidth="1.3" strokeLinejoin="round">
        <ellipse cx="29" cy="36" rx="21" ry="13" transform="rotate(-28 29 36)" />
        <ellipse cx="71" cy="36" rx="21" ry="13" transform="rotate(28 71 36)" />
        <ellipse cx="33" cy="65" rx="14" ry="9" transform="rotate(24 33 65)" />
        <ellipse cx="67" cy="65" rx="14" ry="9" transform="rotate(-24 67 65)" />
      </g>
      <g fill="#F1E3AE" opacity="0.8">
        <ellipse cx="27" cy="34" rx="11" ry="6.2" transform="rotate(-28 27 34)" />
        <ellipse cx="73" cy="34" rx="11" ry="6.2" transform="rotate(28 73 34)" />
        <ellipse cx="33" cy="65" rx="6.5" ry="3.8" transform="rotate(24 33 65)" />
        <ellipse cx="67" cy="65" rx="6.5" ry="3.8" transform="rotate(-24 67 65)" />
      </g>
      <g fill="#FFFFFF" opacity="0.95"><circle cx="21" cy="30" r="2.4" /><circle cx="79" cy="30" r="2.4" /></g>
      <g stroke="#1D2521" strokeWidth="2.4" fill="none" strokeLinecap="round">
        <path d="M44 37 Q38 22 30 16" /><path d="M56 37 Q62 22 70 16" />
      </g>
      <circle cx="30" cy="16" r="3.4" fill="#9A7B24" /><circle cx="70" cy="16" r="3.4" fill="#9A7B24" />
      <ellipse cx="50" cy="55" rx="10.5" ry="20" fill="#1D2521" />
      <circle cx="45.5" cy="49" r="3.2" fill="#FFFFFF" /><circle cx="54.5" cy="49" r="3.2" fill="#FFFFFF" />
      <circle cx="45.9" cy="49.4" r="1.7" fill="#1D2521" /><circle cx="54.9" cy="49.4" r="1.7" fill="#1D2521" />
      <circle cx="45.3" cy="48.6" r="0.7" fill="#FFFFFF" /><circle cx="54.3" cy="48.6" r="0.7" fill="#FFFFFF" />
      <circle cx="41.8" cy="54.5" r="2.2" fill="#9A7B24" opacity="0.85" /><circle cx="58.2" cy="54.5" r="2.2" fill="#9A7B24" opacity="0.85" />
      <path d="M45.5 57 Q50 61.5 54.5 57" stroke="#FFFFFF" strokeWidth="1.8" fill="none" strokeLinecap="round" />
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
