/**
 * Sanad Arc logo mark — geometric isometric S (SA-027, docs/brand/LOGO.md).
 * Owner-directed: clear, transparent, angular (not curved) faceted block S;
 * blue/cyan outer faces, orange inner faces, flat polygon construction.
 * Own geometry; no third-party assets. `dark` kept for API compatibility —
 * the mark is identical on light and dark (transparent background).
 */
export function LogoMark({ size = 22 }: { size?: number; dark?: boolean }) {
  return (
    <svg width={size} height={size} viewBox="-19 -15 112 112" role="img"
      aria-label="Sanad Arc" className="shrink-0">
      <defs>
        <linearGradient id="sanad-s-front" x1="10" y1="0" x2="58" y2="90" gradientUnits="userSpaceOnUse">
          <stop offset="0" stopColor="#38BDF8" />
          <stop offset="0.55" stopColor="#0EA5E9" />
          <stop offset="1" stopColor="#0369A1" />
        </linearGradient>
        <clipPath id="sanad-s-clip">
          <polygon points="14,0 58,0 58,16 30,16 30,30 58,44 58,90 10,90 10,74 38,74 38,60 10,46" />
        </clipPath>
      </defs>
      <polygon points="14,0 58,0 71,-9 27,-9" fill="#22D3EE" />
      <polygon points="58,0 58,16 71,7 71,-9" fill="#0284C7" />
      <polygon points="58,16 30,16 43,7 71,7" fill="#F59E0B" />
      <polygon points="30,16 30,30 43,21 43,7" fill="#FBBF24" />
      <polygon points="30,30 58,44 71,35 43,21" fill="#F97316" />
      <polygon points="58,44 58,90 71,81 71,35" fill="#0369A1" />
      <polygon points="58,90 10,90 23,81 71,81" fill="#0C4A6E" />
      <polygon points="10,90 10,74 23,65 23,81" fill="#EA580C" />
      <polygon points="10,74 38,74 51,65 23,65" fill="#F59E0B" />
      <polygon points="38,74 38,60 51,51 51,65" fill="#FBBF24" />
      <polygon points="38,60 10,46 23,37 51,51" fill="#FB923C" />
      <polygon points="10,46 14,0 27,-9 23,37" fill="#0EA5E9" />
      <polygon points="14,0 58,0 58,16 30,16 30,30 58,44 58,90 10,90 10,74 38,74 38,60 10,46" fill="url(#sanad-s-front)" />
      <g clipPath="url(#sanad-s-clip)">
        <polygon points="14,0 58,0 30,16" fill="#38BDF8" opacity="0.55" />
        <polygon points="14,0 30,16 12,30" fill="#0284C7" opacity="0.55" />
        <polygon points="30,30 58,44 38,60" fill="#0EA5E9" opacity="0.55" />
        <polygon points="10,46 38,60 10,74" fill="#0369A1" opacity="0.55" />
        <polygon points="38,74 58,74 58,90" fill="#38BDF8" opacity="0.55" />
        <polygon points="10,74 38,74 10,90" fill="#0284C7" opacity="0.55" />
      </g>
    </svg>
  );
}
