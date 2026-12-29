// SA-023 display units: the core stays SI metres internally; conversion
// is display-only. Config is module-level, set by App from persisted
// state each render so every display helper respects it.
export type LengthUnit = 'mm' | 'cm' | 'm' | 'ft' | 'in' | 'ftin';
export interface UnitsConfig { unit: LengthUnit; decimals: number }
export const UNITS_KEY = 'sanad-arc:units';
let current: UnitsConfig = { unit: 'm', decimals: 2 };
export function setUnitsConfig(cfg: UnitsConfig): void { current = cfg; }
export function unitsConfig(): UnitsConfig { return current; }
export function loadUnits(): UnitsConfig {
  try {
    const raw = window.localStorage.getItem(UNITS_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as UnitsConfig;
      if (['mm', 'cm', 'm', 'ft', 'in', 'ftin'].includes(parsed.unit)) return parsed;
    }
  } catch { /* fall through */ }
  return { unit: 'm', decimals: 2 };
}
const FACTOR: Record<Exclude<LengthUnit, 'ftin'>, number> = {
  mm: 1000, cm: 100, m: 1, ft: 3.280839895, in: 39.37007874,
};
const LABEL: Record<LengthUnit, string> = {
  mm: 'mm', cm: 'cm', m: 'm', ft: 'ft', in: 'in', ftin: 'ft-in',
};
export const unitLabel = (): string => LABEL[current.unit];
function num(v: number, decimals = current.decimals): string {
  return v.toFixed(decimals);
}
export function uLen(metres: number): string {
  if (current.unit === 'ftin') {
    const totalIn = Math.abs(metres) * FACTOR.in;
    const ft = Math.floor(totalIn / 12);
    const inch = totalIn - ft * 12;
    return `${metres < 0 ? '-' : ''}${ft}'-${num(inch)}"`;
  }
  return `${num(metres * FACTOR[current.unit])} ${LABEL[current.unit]}`;
}
export function uArea(m2: number): string {
  if (current.unit === 'ft' || current.unit === 'in' || current.unit === 'ftin') {
    return `${num(m2 * FACTOR.ft * FACTOR.ft)} ft²`;
  }
  const f = FACTOR[current.unit];
  return `${num(m2 * f * f)} ${LABEL[current.unit]}²`;
}
export function uVol(m3: number): string {
  if (current.unit === 'ft' || current.unit === 'in' || current.unit === 'ftin') {
    return `${num(m3 * FACTOR.ft ** 3)} ft³`;
  }
  const f = FACTOR[current.unit];
  return `${num(m3 * f ** 3)} ${LABEL[current.unit]}³`;
}
/** Convert a core quantity (SI) for display by measure. */
export function uQuantity(value: number, measure: string): string {
  if (measure === 'length') return uLen(value);
  if (measure === 'area') return uArea(value);
  if (measure === 'volume') return uVol(value);
  return `${Math.round(value)}`;
}
/** Numeric value in the current display unit (for editable fields). */
export function displayValue(metres: number): number {
  if (current.unit === 'ftin') return metres * FACTOR.ft;
  return metres * FACTOR[current.unit];
}
/** Convert an editable field value (current display unit) back to metres. */
export function parseDisplay(value: number): number {
  if (current.unit === 'ftin') return value / FACTOR.ft;
  return value / FACTOR[current.unit];
}
export function displayUnitLabel(): string {
  return current.unit === 'ftin' ? 'ft' : LABEL[current.unit];
}
