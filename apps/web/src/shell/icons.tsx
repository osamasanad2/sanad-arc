// SA-019 own inline SVG line-icon set (24px grid, 1.6 stroke).
// Functional symbols only — no third-party/Autodesk assets or trade dress.
import type { ReactNode } from 'react';

const P: Record<string, ReactNode> = {
  globe: <><circle cx="12" cy="12" r="9" /><path d="M3 12h18 M12 3a15 15 0 0 1 0 18 M12 3a15 15 0 0 0 0 18" /></>,
  book: <path d="M5 3h13a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H5z M5 17a2 2 0 0 1 2-2h12 M9 7h6" />,
  logo: <path d="M4 20 L12 4 L20 20 M7.5 13 H16.5" />,
  file: <path d="M6 3h8l4 4v14H6z M14 3v4h4" />,
  new: <path d="M6 3h8l4 4v14H6z M12 10v6 M9 13h6" />,
  open: <path d="M3 8a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />,
  save: <path d="M5 3h11l3 3v15H5z M8 3v5h7V3 M8 21v-7h8v7" />,
  export: <path d="M12 3v11 M7 9l5-5 5 5 M4 17v4h16v-4" />,
  import: <path d="M12 14V3 M7 8l5 5 5-5 M4 17v4h16v-4" />,
  history: <path d="M6 3v12 M6 15a3 3 0 1 0 0 6 3 3 0 0 0 0-6 M6 9a3 3 0 1 0 0 6 M18 6a3 3 0 1 0 0 6 3 3 0 0 0 0-6 M18 12v3a6 6 0 0 1-6 6" />,
  undo: <path d="M8 5L4 9l4 4 M4 9h9a7 7 0 0 1 0 14h-3" />,
  redo: <path d="M16 5l4 4-4 4 M20 9h-9a7 7 0 0 0 0 14h3" />,
  select: <path d="M6 3l13 9-7 1-3 7z" />,
  delete: <path d="M4 7h16 M9 7V4h6v3 M6 7l1 14h10l1-14 M10 11v6 M14 11v6" />,
  move: <path d="M12 3v18 M3 12h18 M12 3l-3 3 M12 3l3 3 M12 21l-3-3 M12 21l3-3 M3 12l3-3 M3 12l3 3 M21 12l-3-3 M21 12l-3 3" />,
  copy: <path d="M8 8h12v13H8z M4 16V3h12" />,
  array: <path d="M4 4h5v5H4z M15 4h5v5h-5z M4 15h5v5H4z M15 15h5v5h-5z" />,
  trim: <path d="M4 20L20 4 M7 4h6v6 M11 20h6v-6" />,
  align: <path d="M5 3v18 M9 7h11 M9 12h7 M9 17h11" />,
  offset: <path d="M4 20L20 4 M8 20L24 4" transform="translate(-2 0)" />,
  copyFloor: <path d="M4 9l8-5 8 5-8 5z M4 14l8 5 8-5 M4 19l8 5 8-5" transform="translate(0 -2)" />,
  add: <path d="M12 5v14 M5 12h14" />,
  rotate: <path d="M20 12a8 8 0 1 1-2.3-5.6 M20 3v5h-5" />,
  mirror: <path d="M12 3v18 M9 7L4 12l5 5z M15 7l5 5-5 5z" />,
  wall: <path d="M3 8h18v8H3z M3 12h18 M8 8v4 M16 8v4 M12 12v4" />,
  floor: <path d="M12 3l9 5-9 5-9-5z M3 13l9 5 9-5" />,
  column: <path d="M7 3h10 M7 21h10 M9 3v18 M15 3v18 M7 7h10 M7 17h10" />,
  beam: <path d="M3 9h18 M3 15h18 M6 9v6 M18 9v6" />,
  door: <path d="M5 21V4a1 1 0 0 1 1-1h9a1 1 0 0 1 1 1v17 M3 21h18 M13 12h.01" />,
  window: <path d="M5 4h14v14H5z M12 4v14 M5 11h14 M3 21h18" />,
  wallOpening: <><path d="M3 21V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v16" /><path d="M8 21v-6a4 4 0 0 1 8 0v6" /><path d="M2 21h20" /></>,
  roof: <path d="M3 12L12 4l9 8 M6 10v10h12V10" />,
  ramp: <><path d="M3 20h18 M3 20L19 8v12 M6.5 17.8l7-5.2" /><circle cx="8" cy="19" r="1.6" /><path d="M15.5 9.5l3.5-1.5-1 3.5" /></>,
  ceiling: <path d="M3 6h18 M6 6v4 M12 6v4 M18 6v4 M4 14h16 M8 18h8" />,
  sofa: <path d="M5 11V8a3 3 0 0 1 3-3h8a3 3 0 0 1 3 3v3 M3 13a2 2 0 0 1 4 0v1h10v-1a2 2 0 0 1 4 0v4H3z M5 20v-3 M19 20v-3" />,
  curtain: <path d="M3 4h18 M6 4c0 6-1.5 8 0 14 M10 4c0 6-1 8 0 14 M14 4c0 6 1 8 0 14 M18 4c0 6 1.5 8 0 14 M4 21h16" />,
  ductRound: <><circle cx="9" cy="12" r="6" /><circle cx="9" cy="12" r="2.5" /><path d="M14 7l7-3 M15 17l6 3" /></>,
  conduit: <path d="M4 20V9a5 5 0 0 1 5-5h11 M4 15V9a5 5 0 0 1 5-5 M8 20v-9 M16 4v5" />,
  manhole: <><circle cx="12" cy="12" r="8" /><circle cx="12" cy="12" r="4" /><path d="M12 4v4 M12 16v4 M4 12h4 M16 12h4" /></>,
  brace: <path d="M5 3v18 M19 3v18 M5 21L19 3 M5 3l14 18" />,
  truss: <path d="M3 18h18 M3 18L12 6l9 12 M7.5 12h9 M12 6v12 M7.5 12L12 18l4.5-6" />,
  valve: <path d="M4 12h4 M16 12h4 M8 8l8 8 M16 8l-8 8 M12 12V5 M8 5h8" />,
  fixture: <path d="M6 4h12v6H6z M8 10v4a4 4 0 0 0 8 0v-4 M12 18v3" />,
  equipment: <path d="M4 5h16v14H4z M4 10h16 M8 15h.01 M12 15h.01 M16 15h.01" />,
  roomSep: <path d="M4 20V8 M4 8h7 M13 8h7v12 M4 20h16" strokeDasharray="3 2" />,
  weather: <path d="M7 18a4 4 0 0 1 0-8 6 6 0 0 1 11 2 3.5 3.5 0 0 1-1 6z M8 21l1-2 M13 21l1-2 M18 21l1-2" />,
  palette: <><circle cx="12" cy="12" r="8" /><path d="M8 9h.01 M12 7h.01 M16 10h.01 M9 15h.01" /></>,
  buildSeq: <path d="M4 20h16 M6 20v-5h12v5 M8 15v-5h8v5 M10 10V6h4v4" />,
  stair: <path d="M3 20h5v-4h5v-4h5V8h3" />,
  level: <path d="M3 7h18 M12 7l-4 6h8z M12 13v8" />,
  grid: <path d="M5 4v16 M12 4v16 M19 4v16 M4 8h16 M4 16h16" />,
  room: <path d="M4 4h16v16H4z M4 12h7v8 M15 15h.01" />,
  dimension: <path d="M3 17h18 M3 13v8 M21 13v8 M6 17l-2-2 2-2 M18 17l2-2-2-2" />,
  text: <path d="M5 5h14 M12 5v14 M9 19h6" />,
  tag: <path d="M4 4h9l7 7-9 9-7-7z M8 8h.01" />,
  view2d: <path d="M4 4h16v16H4z M4 12h8V4 M12 12v8" />,
  view3d: <path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z M4 7.5l8 4.5 8-4.5 M12 12v9" />,
  eye: <path d="M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6S2 12 2 12z M12 12h.01" />,
  sheet: <path d="M5 3h14v18H5z M8 7h8 M8 17h8 M8 20h5" />,
  schedule: <path d="M4 4h16v16H4z M4 9h16 M4 14h16 M10 4v16" />,
  constraint: <path d="M9 15l6-6 M10.5 5.5l2-2a3.5 3.5 0 0 1 5 5l-2 2 M13.5 18.5l-2 2a3.5 3.5 0 0 1-5-5l2-2" />,
  section: <path d="M4 20L20 4 M7 4h6 M11 20h6 M5 11l2-2 M17 15l2-2" />,
  elevation: <path d="M4 21h16 M6 21V8l6-4 6 4v13 M10 21v-5h4v5" />,
  material: <circle cx="12" cy="12" r="8" />,
  type: <path d="M4 6h16 M4 12h16 M4 18h10" />,
  ruler: <path d="M3 17L17 3l4 4L7 21z M8 16l2 2 M11 13l2 2 M14 10l2 2" />,
  sun: <><circle cx="12" cy="12" r="4" /><path d="M12 2v3 M12 19v3 M2 12h3 M19 12h3 M4.5 4.5l2 2 M17.5 17.5l2 2 M19.5 4.5l-2 2 M6.5 17.5l-2 2" /></>,
  tree: <path d="M12 3l5 7h-3l4 6H6l4-6H7z M12 16v5" />,
  north: <path d="M12 3l4 14-4-3-4 3z M12 17v4" />,
  settings: <circle cx="12" cy="12" r="3" />,
  help: <path d="M9 9a3 3 0 1 1 4.6 2.3c-.9.5-1.6 1-1.6 2.2 M12 18h.01" />,
  about: <circle cx="12" cy="12" r="9" />,
  keyboard: <path d="M3 7h18v10H3z M7 11h.01 M11 11h.01 M15 11h.01 M7 14h10" />,
  ai: <path d="M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z M19 16l.8 2.2L22 19l-2.2.8L19 22l-.8-2.2L16 19l2.2-.8z" />,
  flow: <path d="M4 6h6v6H4z M14 12h6v6h-6z M10 9h4a3 3 0 0 1 3 3 M7 12v6h7" />,
  clash: <path d="M3 3h11v11H3z M10 10h11v11H10z M15.5 12.5v4 M15.5 19h.01" />,
  check: <path d="M4 12l5 5L20 6" />,
  duct: <path d="M3 8h13a5 5 0 0 1 0 10H9 M3 13h13" />,
  pipe: <path d="M4 5v10a5 5 0 0 0 5 5h11 M4 10h6a4 4 0 0 1 4 4v1" />,
  cable: <path d="M3 6h18 M3 12h18 M6 6v12 M12 6v12 M18 6v12" />,
  device: <path d="M7 3h10v18H7z M12 8h.01 M12 13h.01" />,
  panel: <path d="M6 3h12v18H6z M9 7h6 M9 11h6 M9 15h3" />,
  light: <circle cx="12" cy="10" r="5" />,
  road: <path d="M6 21L10 3 M18 21L14 3 M12 18v-3 M12 12V9 M12 6V4" />,
  bridge: <path d="M2 17h20 M4 17a8 8 0 0 1 16 0 M8 17v-6 M12 17V8 M16 17v-6" />,
  terrain: <path d="M3 18l5-7 4 4 3-5 6 8z" />,
  foundation: <path d="M12 3v8 M5 11h14l-2 10H7z" />,
  rebar: <path d="M6 3v18 M12 3v18 M18 3v18 M3 8h18 M3 16h18" />,
  load: <path d="M12 3v12 M7 10l5 5 5-5 M4 20h16" />,
  pan: <path d="M8 12V6a1.5 1.5 0 0 1 3 0V5a1.5 1.5 0 0 1 3 0v1a1.5 1.5 0 0 1 3 0v7a7 7 0 0 1-7 7h-.6a7 7 0 0 1-5.6-2.8L2 14.6a1.6 1.6 0 0 1 2.5-1.9L6 14V7a1.5 1.5 0 0 1 2-1.4z" />,
  search: <circle cx="11" cy="11" r="6" />,
  close: <path d="M5 5l14 14 M19 5L5 19" />,
  plus: <path d="M12 5v14 M5 12h14" />,
  windowTab: <path d="M4 5h16v14H4z M4 9h16 M7 7h.01" />,
  defaults: <path d="M4 20h16 M6 20V10l6-6 6 6v10" />,
  language: <circle cx="12" cy="12" r="9" />,
  meshBox: <path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z M4 7.5l8 4.5 8-4.5 M12 12v9 M4 12l8 4.5L20 12" />,
  meshPlane: <path d="M3 17L9 7h12l-6 10z M9 7l3 10 M15 7l-3 10 M6 12h12" />,
  massBox: <path d="M4 20V8l8-4 8 4v12z M4 8l8 4 8-4 M12 12v8 M4 14l8 4 8-4" />,
  massSphere: <path d="M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18 M3 12h18 M12 3c3 3 3 15 0 18 M12 3c-3 3-3 15 0 18" />,
  massLoft: <path d="M6 21c6-2 6-6 3-9s-1-6 3-9 M18 21c-6-2-6-6-3-9s1-6-3-9 M6 21h12 M9 12h6 M12 3h0" />,
  massSweep: <path d="M3 18c6 0 6-10 12-10h6 M3 21c6 0 6-10 12-10 M15 5a3 3 0 1 0 0 6a3 3 0 0 0 0-6" />,
  pushPull: <path d="M4 9l6-3 6 3-6 3z M4 9v6l6 3v-6 M16 9v6l-6 3 M14 15h7 M18 12l3 3-3 3 M7 15H3 M6 12L3 15l3 3" transform="translate(0 -1)" />,
  meshCylinder: <path d="M6 5a6 2.5 0 0 1 12 0a6 2.5 0 0 1-12 0 M6 5v14a6 2.5 0 0 0 12 0V5 M6 12a6 2.5 0 0 0 12 0" />,
  play: <path d="M7 4l13 8-13 8z" />,
  film: <path d="M4 4h16v16H4z M4 9h16 M4 15h16 M9 4v16 M15 4v16" />,
  mic: <path d="M12 3a3 3 0 0 1 3 3v5a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3z M5 11a7 7 0 0 0 14 0 M12 18v3 M8 21h8" />,
  image: <path d="M4 5h16v14H4z M4 16l5-5 3 3 3-4 5 6 M9 9h.01" />,
  ar: <path d="M7 3h7l4 4v14H7z M14 3v4h4 M10 17l3-6 3 6 M11.2 14.5h3.6" transform="translate(-2 0)" />,
  scale: <path d="M4 20h16 M4 20V4 M4 20l7-7 M11 13l3-3 M14 10l6-6 M15 4h5v5" />,
  stretch: <path d="M3 12h18 M3 12l4-4 M3 12l4 4 M21 12l-4-4 M21 12l-4 4 M12 5v14" />,
  lengthen: <path d="M3 17h13 M16 17l5-5 M13 20l8-8 M3 13v8" />,
  split: <path d="M3 12h7 M14 12h7 M12 4v5 M12 15v5 M9 9l3 3 3-3" />,
  join: <path d="M3 12h6 M15 12h6 M9 8l6 4-6 4 M15 8l-6 4 6 4" transform="translate(0 0)" />,
  chamfer: <path d="M4 20V9l5-5h11 M4 20h16 M9 4l11 11" />,
  fillet: <path d="M4 20V10a6 6 0 0 1 6-6h10 M4 20h16" />,
  explode: <path d="M12 3v5 M12 16v5 M3 12h5 M16 12h5 M6 6l3.5 3.5 M14.5 14.5L18 18 M18 6l-3.5 3.5 M9.5 14.5L6 18" />,
  pin: <path d="M9 4h6l-1 7 3 3H7l3-3z M12 14v7" />,
  matchType: <path d="M5 4h6v6H5z M13 14h6v6h-6z M11 7h6a2 2 0 0 1 2 2v5 M13 17H7a2 2 0 0 1-2-2V9" />,
  createSimilar: <path d="M8 8h11v11H8z M5 16V5h11 M13.5 11v5 M11 13.5h5" />,
  measure: <path d="M3 17L17 3l4 4L7 21z M8 16l2 2 M11 13l2 2 M14 10l2 2" />,
  paint: <path d="M5 4h9v6H5z M14 7h4v4h-6v3 M10 14h4v7h-4z" />,
  editProfile: <path d="M4 20V8l8-4 8 4v12z M4 8h16 M12 4v16 M8 12h.01 M16 12h.01" />,
  extend: <path d="M3 18h10 M13 18l8-8 M16 6h5v5 M3 14v8" />,
  generic: <rect x="5" y="5" width="14" height="14" rx="2" />,
};

export function Icon({ name, size = 22 }: { name: string; size?: number }): JSX.Element {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.6}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      className="shrink-0"
    >
      {P[name] ?? P.generic}
      {name === 'material' && <path d="M12 4a8 8 0 0 1 0 16z" fill="currentColor" stroke="none" opacity={0.35} />}
      {name === 'settings' && <path d="M12 2v3 M12 19v3 M2 12h3 M19 12h3 M5 5l2 2 M17 17l2 2 M19 5l-2 2 M7 17l-2 2" />}
      {name === 'about' && <path d="M12 11v6 M12 7h.01" />}
      {name === 'language' && <path d="M3 12h18 M12 3c3 3.5 3 14.5 0 18 M12 3c-3 3.5-3 14.5 0 18" />}
      {name === 'search' && <path d="M16 16l5 5" />}
      {name === 'light' && <path d="M9 20h6 M10 17h4" />}
    </svg>
  );
}
