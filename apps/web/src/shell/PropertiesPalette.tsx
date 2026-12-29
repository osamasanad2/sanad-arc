// SA-019 Properties palette: type selector (SA-020: functional via core
// ChangeType), dimensions from core state/takeoff, editable name
// via RenameElement, view properties when nothing is selected, takeoff.
import { type CoreResponse, type ElementState, type ProjectState } from '../model';
import type { ShellStrings } from './i18n-shell';
import type { Strings } from '../i18n';
import { uQuantity } from '../units';

interface Props {
  s: ShellStrings;
  t: Strings;
  rtl: boolean;
  state: ProjectState | null;
  response: CoreResponse | null;
  selected: ElementState | null;
  infoRows: [string, string][] | null;
  onRenameElement: (id: string, name: string) => void;
  onChangeType: (id: string, typeId: string) => void;
  onRenameProject: (name: string) => void;
  activeViewName: string;
  scaleLabel: string;
}

function Group({ title, children }: { title: string; children: React.ReactNode }): JSX.Element {
  return (
    <section className="border-b border-slate-200 px-3 py-2.5">
      <h3 className="mb-1.5 text-[11px] font-semibold uppercase tracking-wide text-slate-400">
        {title}
      </h3>
      {children}
    </section>
  );
}
function Row({ k, v }: { k: string; v: string }): JSX.Element {
  return (
    <div className="flex justify-between gap-2 py-0.5 text-[13px]">
      <dt className="text-slate-500">{k}</dt>
      <dd className="truncate font-medium text-slate-800" title={v}>{v}</dd>
    </div>
  );
}

export default function PropertiesPalette(p: Props): JSX.Element {
  const { s, t, state, selected } = p;
  const family = selected && 'type_id' in selected.kind ? selected.kind.kind : null;
  const familyTypes = family ? (state?.types ?? []).filter((ty) => ty.kind.family === family) : [];
  const currentTypeId =
    selected && 'type_id' in selected.kind ? selected.kind.type_id : '';
  return (
    <aside className="flex w-72 shrink-0 flex-col overflow-y-auto border-s border-slate-300 bg-white">
      <div className="border-b border-slate-200 px-3 py-2 text-[13px] font-semibold text-slate-800">
        {s.properties}
      </div>
      {!state?.initialized ? (
        <p className="px-3 py-3 text-[13px] text-slate-500">{s.noProject}</p>
      ) : (
        <>
          <Group title={t.project}>
            <form className="flex gap-1" onSubmit={(e) => {
              e.preventDefault();
              p.onRenameProject(String(new FormData(e.currentTarget).get('project-rename') ?? ''));
            }}>
              <input key={`project-${p.response?.revision}`} name="project-rename"
                aria-label={t.projectName} defaultValue={state.name}
                className="min-w-0 flex-1 rounded border border-slate-300 px-2 py-1 text-[13px] font-medium" />
              <button type="submit" className="rounded border border-slate-300 px-2 py-1 text-[13px] hover:bg-slate-100">
                {t.rename}
              </button>
            </form>
            <dl className="mt-1"><Row k={s.discipline} v={s.allDisciplines} /></dl>
          </Group>

          {selected && p.infoRows ? (
            <>
              <Group title={s.typeSelector}>
                <select value={currentTypeId} title={s.changeTypeHint}
                  aria-label={s.typeSelector}
                  disabled={familyTypes.length === 0}
                  onChange={(e) => {
                    if (e.target.value !== currentTypeId) {
                      p.onChangeType(selected.id, e.target.value);
                    }
                  }}
                  className="w-full rounded border border-slate-300 bg-white px-2 py-1.5 text-[13px] disabled:cursor-not-allowed disabled:opacity-60">
                  {familyTypes.map((ty) => (
                    <option key={ty.id} value={ty.id}>{ty.name}</option>
                  ))}
                </select>
                <p className="mt-1 text-[11px] text-slate-400">{s.changeTypeHint}</p>
              </Group>
              <Group title={s.identity}>
                <form className="mb-1 flex gap-1" onSubmit={(e) => {
                  e.preventDefault();
                  p.onRenameElement(selected.id,
                    String(new FormData(e.currentTarget).get('element-rename') ?? ''));
                }}>
                  <input key={`${selected.id}-${p.response?.revision}`} name="element-rename"
                    aria-label={t.elementName} defaultValue={selected.name}
                    className="min-w-0 flex-1 rounded border border-slate-300 px-2 py-1 text-[13px]" />
                  <button type="submit" className="rounded border border-slate-300 px-2 py-1 text-[13px] hover:bg-slate-100">
                    {t.rename}
                  </button>
                </form>
                <dl>
                  <Row k="Id" v={selected.id.slice(0, 8)} />
                  {p.infoRows.map(([k, v]) => <Row key={k} k={k} v={v} />)}
                </dl>
              </Group>
            </>
          ) : (
            <Group title={s.viewProps}>
              <dl>
                <Row k={s.activeView} v={p.activeViewName} />
                <Row k={s.scale} v={p.scaleLabel} />
                <Row k={s.discipline} v={s.allDisciplines} />
              </dl>
              <p className="mt-1.5 text-[13px] text-slate-500">{t.noSelection}</p>
            </Group>
          )}

          <Group title={t.quantities}>
            {!p.response?.takeoff_totals || p.response.takeoff_totals.length === 0 ? (
              <p className="text-[13px] text-slate-500">{t.noQuantities}</p>
            ) : (
              <table className="w-full text-[13px]">
                <tbody>
                  {p.response.takeoff_totals.map((tot, i) => (
                    <tr key={i} className="border-b border-slate-100">
                      <td className="py-1 text-slate-600">
                        {tot.type_id
                          ? (state.types.find((ty) => ty.id === tot.type_id)?.name ?? '')
                          : ''}{' '}
                        {t.measures[tot.measure]}
                      </td>
                      <td className={`py-1 font-mono ${p.rtl ? 'text-left' : 'text-right'}`} dir="ltr">
                        {uQuantity(tot.value, tot.measure)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
            <p className="mt-1 text-[11px] text-slate-400">{t.grossNote}</p>
          </Group>
          <p className="px-3 py-2 text-[11px] leading-relaxed text-slate-400">{t.footer}</p>
        </>
      )}
    </aside>
  );
}
