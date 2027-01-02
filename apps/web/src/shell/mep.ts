// SA-105 MEP networks: shared system metadata (labels EN/AR,
// plan/3D colours). All engineering values come from the core
// report (state.mep) — this file only names and colours them.
// Basic check only, not code design (core note says the same).

export type MepSystemTag =
  | 'domestic_water' | 'drainage' | 'hvac_supply' | 'hvac_return' | 'electrical';

export const MEP_SYSTEMS: {
  tag: MepSystemTag; en: string; ar: string; color: string; color3d: number;
  /** Segment items that may carry the system (mirrors core). */
  items: string[];
}[] = [
  { tag: 'domestic_water', en: 'Domestic water', ar: 'مياه منزلية',
    color: '#0284c7', color3d: 0x0284c7, items: ['pipe', 'network_pipe'] },
  { tag: 'drainage', en: 'Drainage', ar: 'صرف صحي',
    color: '#65a30d', color3d: 0x65a30d, items: ['pipe', 'network_pipe'] },
  { tag: 'hvac_supply', en: 'HVAC supply', ar: 'تكييف — تغذية',
    color: '#0891b2', color3d: 0x0891b2, items: ['duct_rectangular', 'duct_round'] },
  { tag: 'hvac_return', en: 'HVAC return', ar: 'تكييف — راجع',
    color: '#7c3aed', color3d: 0x7c3aed, items: ['duct_rectangular', 'duct_round'] },
  { tag: 'electrical', en: 'Electrical', ar: 'كهرباء',
    color: '#d97706', color3d: 0xd97706, items: ['cable_tray', 'conduit'] },
];

export const mepSystemMeta = (tag: string) =>
  MEP_SYSTEMS.find((s) => s.tag === tag);

export const mepSystemLabel = (tag: string, ar: boolean): string => {
  const meta = mepSystemMeta(tag);
  return meta ? (ar ? meta.ar : meta.en) : tag;
};

export const MEP_SEGMENT_ITEMS = [
  'pipe', 'network_pipe', 'duct_rectangular', 'duct_round', 'cable_tray', 'conduit',
];

export const isMepSegmentItem = (item: string): boolean =>
  MEP_SEGMENT_ITEMS.includes(item);

export const MEP_TERMINAL_ITEMS = [
  'plumbing_fixture', 'mechanical_equipment', 'electrical_device',
  'electrical_panel', 'valve',
];

export const isMepTerminalItem = (item: string): boolean =>
  MEP_TERMINAL_ITEMS.includes(item);

/** Systems a segment item may carry (for selectors). */
export const systemsForItem = (item: string) =>
  MEP_SYSTEMS.filter((s) => s.items.includes(item));

export const defaultSystemForItem = (item: string): MepSystemTag =>
  systemsForItem(item)[0]?.tag ?? 'domestic_water';

export const mepNote = (ar: boolean): string => ar
  ? 'فحص أساسي فقط — ليس تصميمًا كوديًا. التدفق/الحمل يجمع طلبات الأطراف التي تدخلها حتى المصدر، والسرعة = Q/A مقابل حدّك أنت.'
  : 'Basic check only — not code design. Flow/load accumulate your terminal demands to the source; velocity = Q/A vs your limit.';

export const fittingLabel = (kind: string, ar: boolean): string => {
  const labels: Record<string, [string, string]> = {
    elbow: ['elbow', 'كوع'], coupling: ['coupling', 'وصلة مستقيمة'],
    tee: ['tee', 'تيه'], cross: ['cross', 'صليبة'], junction: ['junction', 'تقاطع'],
  };
  const hit = labels[kind];
  return hit ? (ar ? hit[1] : hit[0]) : kind;
};
