// SA-104 vector PDF sheet export: a minimal hand-written PDF 1.4
// writer (no dependency). Everything on the sheet is real vector
// content — polygon paths, lines and selectable Helvetica text —
// never a raster screenshot. Honest limit: the standard Type1 font
// has no Arabic glyphs, so non-Latin text is replaced with '?' in
// the PDF (the on-screen sheet keeps full EN/AR); embedding a font
// is future work.
import type { ScheduleTable, SheetProjection } from '../model';

export type PdfViewport = {
  title: string;
  projection: SheetProjection;
  showLevels: boolean;
};

const KIND_RGB: Record<string, [number, number, number]> = {
  wall: [0.2, 0.25, 0.33], floor: [0.58, 0.64, 0.72], column: [0.71, 0.33, 0.04],
  beam: [0.57, 0.25, 0.05], door: [0.09, 0.64, 0.29], window: [0.01, 0.51, 0.78],
  stair: [0.49, 0.23, 0.93], ramp: [0.49, 0.23, 0.93], roof: [0.75, 0.11, 0.24],
  ceiling: [0.39, 0.45, 0.55], component: [0.02, 0.59, 0.41], mesh: [0.86, 0.15, 0.47],
};

const esc = (text: string) => text
  .replace(/[^\x20-\x7E]/g, '?')
  .replace(/\\/g, '\\\\').replace(/\(/g, '\\(').replace(/\)/g, '\\)');
const n = (v: number) => (Math.round(v * 100) / 100).toString();

/** Build a one-page A3-landscape sheet PDF and return its bytes. */
export function sheetPdf(args: {
  projectName: string; sheetNo: string; title: string; scale: string;
  date: string; viewports: PdfViewport[]; schedule: ScheduleTable | null;
}): Uint8Array {
  const W = 1190.55; // A3 landscape, pt
  const H = 841.89;
  const ops: string[] = [];
  const text = (x: number, y: number, size: number, value: string, bold = false) => {
    ops.push(`BT /${bold ? 'F2' : 'F1'} ${size} Tf ${n(x)} ${n(y)} Td (${esc(value)}) Tj ET`);
  };
  const line = (x1: number, y1: number, x2: number, y2: number, w = 0.7) => {
    ops.push(`${n(w)} w ${n(x1)} ${n(y1)} m ${n(x2)} ${n(y2)} l S`);
  };
  const rect = (x: number, y: number, w: number, h: number, width = 0.7) => {
    ops.push(`${n(width)} w ${n(x)} ${n(y)} ${n(w)} ${n(h)} re S`);
  };

  // Sheet border + header.
  ops.push('0 0 0 RG 0 0 0 rg');
  rect(24, 24, W - 48, H - 48, 1.6);
  text(40, H - 58, 18, args.title, true);
  text(W - 260, H - 58, 12, `${args.sheetNo}   ${args.scale}`);

  // Viewports: grid over the drawing area (schedule + title block
  // occupy the bottom strip).
  const areaX = 40; const areaY = 250; const areaW = W - 80; const areaH = H - 90 - areaY;
  const count = Math.max(args.viewports.length, 1);
  const cols = count <= 1 ? 1 : 2;
  const rows = Math.ceil(count / cols);
  const cellW = areaW / cols; const cellH = areaH / rows;
  args.viewports.forEach((viewport, index) => {
    const cx = areaX + (index % cols) * cellW;
    const cy = areaY + areaH - (Math.floor(index / cols) + 1) * cellH;
    rect(cx + 4, cy + 4, cellW - 8, cellH - 8, 0.5);
    text(cx + 12, cy + cellH - 22, 11, viewport.title, true);
    const [minU, minV, maxU, maxV] = viewport.projection.bounds;
    const spanU = Math.max(maxU - minU, 1); const spanV = Math.max(maxV - minV, 1);
    const pad = Math.max(spanU, spanV) * 0.08 + 0.5;
    const scale = Math.min((cellW - 40) / (spanU + 2 * pad), (cellH - 60) / (spanV + 2 * pad));
    const X = (u: number) => cx + cellW / 2 + (u - (minU + maxU) / 2) * scale;
    const Y = (v: number) => cy + (cellH - 30) / 2 + (v - (minV + maxV) / 2) * scale;
    if (viewport.showLevels) {
      ops.push('0.01 0.51 0.78 RG [6 4] 0 d');
      for (const [name, z] of viewport.projection.levels) {
        line(cx + 8, Y(z), cx + cellW - 8, Y(z), 0.5);
        ops.push('0.01 0.51 0.78 rg');
        text(cx + 12, Y(z) + 3, 8, `${name} ${z.toFixed(2)}`);
        ops.push('0 0 0 rg');
      }
      ops.push('[] 0 d');
    }
    for (const shape of viewport.projection.shapes) {
      if (shape.polygon.length < 2) continue;
      const [r, g, b] = KIND_RGB[shape.kind] ?? [0.28, 0.33, 0.41];
      const alpha = shape.cut ? 0.85 : 0.35;
      // Fill with the kind colour lightened toward white by alpha
      // (PDF transparency groups are avoided on purpose).
      const fr = r * alpha + (1 - alpha); const fg = g * alpha + (1 - alpha);
      const fb = b * alpha + (1 - alpha);
      ops.push(`${n(fr)} ${n(fg)} ${n(fb)} rg ${n(r)} ${n(g)} ${n(b)} RG ${shape.cut ? 1.6 : 0.8} w`);
      const path = shape.polygon
        .map(([u, v], i) => `${n(X(u))} ${n(Y(v))} ${i === 0 ? 'm' : 'l'}`)
        .join(' ');
      ops.push(`${path} h B`);
    }
    ops.push('0 0 0 RG 0 0 0 rg');
    if (viewport.projection.shapes.length === 0) {
      text(cx + cellW / 2 - 60, cy + cellH / 2, 11, 'No elements in this view');
    }
  });

  // Schedule table (vector text + ruling lines), bottom-left.
  if (args.schedule) {
    const table = args.schedule;
    const tx = 40; let ty = 226;
    text(tx, ty, 12, table.title, true);
    ty -= 8;
    const colW = Math.min(150, (W - 420) / Math.max(table.columns.length, 1));
    const rowH = 13;
    const drawRow = (cells: string[], bold: boolean) => {
      ty -= rowH;
      cells.forEach((cell, i) => {
        rect(tx + i * colW, ty, colW, rowH, 0.4);
        text(tx + i * colW + 4, ty + 4, 8, cell.slice(0, 26), bold);
      });
    };
    drawRow(table.columns, true);
    for (const row of table.rows.slice(0, 11)) drawRow(row, false);
    if (table.rows.length > 11) {
      text(tx, ty - 14, 8, `... ${table.rows.length - 11} more rows (export CSV for the full table)`);
    }
  }

  // Title block, bottom-right.
  const bx = W - 360; const by = 40; const bw = 320; const bh = 150;
  rect(bx, by, bw, bh, 1.2);
  const fields: [string, string][] = [
    ['Project', args.projectName || '-'],
    ['Sheet', args.sheetNo],
    ['Title', args.title],
    ['Scale', args.scale],
    ['Date', args.date],
    ['Drawn with', 'Sanad Arc (vector PDF)'],
  ];
  fields.forEach(([key, value], i) => {
    const y = by + bh - (i + 1) * (bh / fields.length);
    line(bx, y, bx + bw, y, 0.5);
    line(bx + 90, y, bx + 90, y + bh / fields.length, 0.5);
    text(bx + 8, y + 8, 9, key, true);
    text(bx + 98, y + 8, 9, value.slice(0, 38));
  });

  const content = ops.join('\n');
  const objects: string[] = [
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${n(W)} ${n(H)}] `
      + '/Resources << /Font << /F1 4 0 R /F2 5 0 R >> >> /Contents 6 0 R >>',
    '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>',
    '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>',
    `<< /Length ${content.length} >>\nstream\n${content}\nendstream`,
  ];
  let pdf = '%PDF-1.4\n';
  const offsets: number[] = [];
  objects.forEach((body, i) => {
    offsets.push(pdf.length);
    pdf += `${i + 1} 0 obj\n${body}\nendobj\n`;
  });
  const xrefAt = pdf.length;
  pdf += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const offset of offsets) {
    pdf += `${offset.toString().padStart(10, '0')} 00000 n \n`;
  }
  pdf += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xrefAt}\n%%EOF\n`;
  return new TextEncoder().encode(pdf);
}

/** CSV for a schedule table (RFC-4180 quoting, UTF-8 BOM for Excel). */
export function scheduleCsv(table: ScheduleTable): string {
  const cell = (value: string) => (/[",\n]/.test(value)
    ? `"${value.replace(/"/g, '""')}"` : value);
  const lines = [table.columns, ...table.rows]
    .map((row) => row.map(cell).join(','));
  return `﻿${lines.join('\r\n')}\r\n`;
}

export function downloadBytes(bytes: Uint8Array, filename: string, type: string): void {
  const blob = new Blob([bytes.buffer as ArrayBuffer], { type });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  a.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 4000);
}
