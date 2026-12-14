// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / parts / Logo
//  A quiet line, and the moment it stopped being quiet.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

export function Logo() {
  return (
    <span className="logo">
      <svg width="44" height="28" viewBox="0 0 44 28" fill="none" aria-hidden="true">
        <path
          d="M2 20H17L22 8L27 25L31 15L34 20H42"
          stroke="currentColor"
          strokeWidth="2.6"
          strokeLinejoin="round"
          strokeLinecap="round"
        />
        <circle cx="22" cy="6" r="4.5" className="stray" />
      </svg>
      bazus
    </span>
  );
}
