/**
 * Sanad Arc logo mark — "Arc Node" (SA-024, see docs/brand/LOGO.md).
 * A structural arch (the Arc) holding a continuous S spine (Sanad),
 * with an amber grid node on the arch: a BIM snap point where every
 * discipline meets on one model. Own geometric identity; no third-party assets.
 */
export function LogoMark({ size = 22, dark = true }: { size?: number; dark?: boolean }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      role="img"
      aria-label="Sanad Arc"
      className="shrink-0"
    >
      <defs>
        <linearGradient id="sanad-arc-grad" x1="14" y1="54" x2="50" y2="14" gradientUnits="userSpaceOnUse">
          <stop offset="0" stopColor="#0284C7" />
          <stop offset="0.55" stopColor="#38BDF8" />
          <stop offset="1" stopColor="#2DD4BF" />
        </linearGradient>
      </defs>
      <path d="M16 54V32a16 16 0 0 1 32 0v22" fill="none" stroke="url(#sanad-arc-grad)" strokeWidth="7.5" strokeLinecap="round" />
      <path
        d="M39.5 27.2c-1.9-2.7-4.8-4.2-7.8-4.2-4.5 0-7.7 2.8-7.7 6.6 0 8.8 15.8 5 15.8 13 0 4-3.5 6.8-8.2 6.8-3.4 0-6.5-1.7-8.4-4.6"
        fill="none"
        stroke={dark ? '#FFFFFF' : '#0B1F3A'}
        strokeWidth="5"
        strokeLinecap="round"
      />
      <circle cx="45.3" cy="20.7" r="4.6" fill="#F59E0B" stroke={dark ? '#0F172A' : '#FFFFFF'} strokeWidth="2" />
    </svg>
  );
}
