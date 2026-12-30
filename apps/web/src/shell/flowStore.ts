// SA-074 Sanad Flow graph persistence.
// The graph belongs to the project: it is embedded in the project
// payload under `sanad_flow_graph`, which covers both the
// localStorage project save (App embeds on save, extracts on load)
// and the .sanad file (same payload inside the envelope). The
// pre-SA-074 standalone localStorage key is still written/read so
// older saves keep loading and the panel works before a project
// save round-trips.
import type { FlowGraph } from '../model';

export const FLOW_KEY = 'sanad-arc:flow-graph';
export const FLOW_PROJECT_FIELD = 'sanad_flow_graph';

const KNOWN_KINDS = new Set([
  'number', 'slider', 'point', 'wall', 'component', 'array', 'merge',
  'grid', 'column', 'mass_box', 'loft',
]);

function isGraph(value: unknown): value is FlowGraph {
  if (!value || typeof value !== 'object') return false;
  const g = value as { nodes?: unknown; wires?: unknown };
  return Array.isArray(g.nodes) && Array.isArray(g.wires);
}

/** Drop nodes of unknown/future kinds (and their wires) so a graph
 * saved by a newer version loads gracefully instead of crashing. */
export function sanitizeFlowGraph(graph: FlowGraph): { graph: FlowGraph; dropped: number } {
  const nodes = graph.nodes.filter(
    (n) => n && typeof n.id === 'string' && n.kind && KNOWN_KINDS.has(n.kind.node),
  );
  const ids = new Set(nodes.map((n) => n.id));
  const wires = graph.wires.filter(
    (w) => w && ids.has(w.from_node) && ids.has(w.to_node),
  );
  return {
    graph: { nodes, wires },
    dropped: graph.nodes.length - nodes.length,
  };
}

export function readStoredFlowGraph(): FlowGraph | null {
  try {
    const raw = window.localStorage.getItem(FLOW_KEY);
    if (!raw) return null;
    const parsed: unknown = JSON.parse(raw);
    return isGraph(parsed) ? sanitizeFlowGraph(parsed).graph : null;
  } catch {
    return null;
  }
}

export function writeStoredFlowGraph(graph: FlowGraph): void {
  try {
    window.localStorage.setItem(FLOW_KEY, JSON.stringify(graph));
  } catch { /* storage full/blocked: project payload still carries it on save */ }
}

export function clearStoredFlowGraph(): void {
  try {
    window.localStorage.removeItem(FLOW_KEY);
  } catch { /* ignore */ }
}

/** Return a copy of the project payload with the current flow graph
 * embedded (no-op when there is no graph or payload is not an object). */
export function embedFlowGraph(project: unknown): unknown {
  if (!project || typeof project !== 'object' || Array.isArray(project)) return project;
  const graph = readStoredFlowGraph();
  if (!graph || graph.nodes.length === 0) return project;
  return { ...(project as Record<string, unknown>), [FLOW_PROJECT_FIELD]: graph };
}

/** Split an embedded flow graph out of a project payload. The graph
 * (when present and valid) becomes the stored graph; the returned
 * project is what the core `load_state` op receives. */
export function extractFlowGraph(project: unknown): { project: unknown; graph: FlowGraph | null } {
  if (!project || typeof project !== 'object' || Array.isArray(project)) {
    return { project, graph: null };
  }
  const obj = { ...(project as Record<string, unknown>) };
  const raw = obj[FLOW_PROJECT_FIELD];
  delete obj[FLOW_PROJECT_FIELD];
  if (!isGraph(raw)) return { project: obj, graph: null };
  const { graph } = sanitizeFlowGraph(raw);
  writeStoredFlowGraph(graph);
  return { project: obj, graph };
}
