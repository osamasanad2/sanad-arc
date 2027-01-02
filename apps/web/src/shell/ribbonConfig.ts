// SA-019 declarative ribbon registry: single source for ribbon, File menu
// and Ctrl+K palette. A tool is live ONLY if `action` names a real handler
// (core command or real shell behavior); otherwise `planned` carries its
// milestone and it renders disabled — never a fake enabled button.
import type { ShellStrings } from './i18n-shell';

export type TabId = keyof ShellStrings['tabs'];
export type ToolId = keyof ShellStrings['tools'];
export interface RibbonTool {
  id: ToolId;
  icon: string;
  action?: string; // live handler id (see App dispatchAction)
  planned?: string; // milestone label, e.g. 'M9'
  shortcut?: string;
  needsProject?: boolean; // default true for live tools except file/help
}
export interface RibbonPanel {
  id: keyof ShellStrings['panels'];
  tools: RibbonTool[];
}
export interface RibbonTab {
  id: TabId;
  panels: RibbonPanel[];
}

const live = (id: ToolId, icon: string, action = id as string, shortcut?: string): RibbonTool => ({
  id, icon, action, shortcut,
});
const planned = (id: ToolId, icon: string, milestone: string): RibbonTool => ({
  id, icon, planned: milestone,
});
const modifyPanel: RibbonPanel = {
  id: 'modify',
  tools: [
    live('select', 'select', 'tool:select', 'SE'),
    live('move', 'move', 'tool:move', 'MV'),
    live('copy', 'copy', 'tool:copy', 'CO'),
    live('copyFloor', 'copyFloor', 'create:copyFloor', 'CF'),
    live('rotate', 'rotate', 'modify:rotate', 'RO'),
    live('mirror', 'mirror', 'tool:mirror', 'MI'),
    live('array', 'array', 'modify:array', 'AR'),
    live('scale', 'scale', 'modify:scale', 'SC'),
    live('align', 'align', 'modify:align', 'AL'),
    live('offset', 'offset', 'modify:offset', 'O'),
    live('trim', 'trim', 'modify:trim', 'TR'),
    live('extend', 'extend', 'modify:extend', 'EX'),
    live('stretch', 'stretch', 'modify:stretch', 'S'),
    live('lengthen', 'lengthen', 'modify:lengthen', 'LEN'),
    live('split', 'split', 'modify:split', 'BR'),
    live('join', 'join', 'modify:join', 'J'),
    live('chamfer', 'chamfer', 'modify:chamfer', 'CHA'),
    live('fillet', 'fillet', 'modify:fillet', 'F'),
    live('explode', 'explode', 'modify:explode', 'X'),
    live('pin', 'pin', 'modify:pin', 'PIN'),
    live('matchType', 'matchType', 'modify:matchType', 'MA'),
    live('createSimilar', 'createSimilar', 'modify:createSimilar', 'CS'),
    live('measure', 'measure', 'modify:measure', 'MEA'),
    live('paint', 'paint', 'modify:paint', 'PAINT'),
    live('editProfile', 'editProfile', 'modify:editProfile', 'EP'),
    // SA-108 mesh refinement on the selected mesh/mass element.
    live('refineMesh', 'meshBox', 'mesh:refine'),
    live('smoothMesh', 'meshBox', 'mesh:smooth'),
    live('decimateMesh', 'meshBox', 'mesh:decimate'),
    live('delete', 'delete', 'delete', 'E'),
  ],
};
const datumPanel: RibbonPanel = {
  id: 'datum',
  tools: [live('level', 'level', 'create:level'), live('grid', 'grid', 'tool:grid', 'GR'),
    planned('refPlane', 'grid', 'M4')],
};

// SA-080 Revit-logical default order: Architecture → Interior →
// Components → Structure → Systems/MEP (Electrical/Mechanical/
// Plumbing adjacent) → Mass → Civil/Infrastructure/Environment →
// Annotate → Analysis → Modify → Materials/Animation/AI → Manage →
// View/Window/Help → Sanad Flow prominent last. File/Edit/View stay
// compact beside the logo (SA-062). The contextual Sketch tab is
// NOT in this list: it appears only while sketching (Revit mode).
export const RIBBON: RibbonTab[] = [
  { id: 'file', panels: [{ id: 'project', tools: [
    live('new', 'new', 'new', 'Ctrl+N'), live('open', 'open', 'open', 'Ctrl+O'),
    live('save', 'save', 'save', 'Ctrl+S'), live('export', 'export', 'export'), live('exportIfc', 'export', 'exportIfc'),
    live('import', 'import', 'import:open'), live('clientTourTool', 'film', 'tour:export', 'TOUR'),
  ] }] },
  { id: 'edit', panels: [
    { id: 'history', tools: [live('undo', 'undo', 'undo', 'Ctrl+Z'), live('redo', 'redo', 'redo', 'Ctrl+Y')] },
    modifyPanel,
  ] },
  { id: 'architecture', panels: [
    { id: 'build', tools: [
      live('wall', 'wall', 'tool:wall', 'WA'), live('door', 'door', 'tool:door', 'DR'),
      live('window', 'window', 'tool:window', 'WN'),
      live('componentsTool', 'room', 'components:open', 'CMP'),
      live('createComponent', 'add', 'studio:open', 'STUDIO'),
      live('column', 'column', 'tool:column', 'CL'),
      live('roof', 'roof', 'tool:roof', 'RF'), live('ceiling', 'ceiling', 'tool:ceiling', 'CE'),
      live('floor', 'floor', 'tool:floor', 'FL'),
    ] },
    { id: 'circulation', tools: [
      live('stair', 'stair', 'tool:stair', 'ST'), live('ramp', 'ramp', 'tool:ramp', 'RP'),
    ] },
    { id: 'model', tools: [
      live('massProfile', 'massBox', 'sketch:mass', 'MASS'),
      live('massBox', 'massBox', 'tool:massBox'),
      live('massSphere', 'massSphere', 'tool:massSphere', 'SPHERE'),
      live('massLoft', 'massLoft', 'tool:massLoft', 'LOFT'),
      live('massSweep', 'massSweep', 'tool:massSweep', 'SWEEP'),
      live('meshProfile', 'meshPlane', 'sketch:mesh', 'MSK'),
      live('pushPull', 'pushPull', 'tool:pushPull', 'PP'),
      live('meshBox', 'meshBox', 'tool:meshBox', 'MB'),
      live('meshPlane', 'meshPlane', 'tool:meshPlane', 'MP'),
      live('meshCylinder', 'meshCylinder', 'tool:meshCylinder', 'MC'),
    ] },
    { id: 'openingPanel', tools: [
      live('wallOpening', 'wallOpening', 'tool:wallOpening', 'WO'),
    ] },
    datumPanel,
    { id: 'room', tools: [live('room', 'room', 'tool:room', 'RM'), live('roomSeparator', 'roomSep', 'tool:roomSeparator', 'RS'),
      planned('area', 'room', 'M4')] },
    modifyPanel,
  ] },
  { id: 'interior', panels: [
    { id: 'components', tools: [
      live('componentsTool', 'room', 'components:open', 'CMP'),
      live('createComponent', 'add', 'studio:open', 'STUDIO'),
      live('furniture', 'sofa', 'components:Furniture'),
      live('curtains', 'curtain', 'components:Interior'),
      live('interiorLighting', 'light', 'components:Lighting'),
    ] },
    { id: 'finishes', tools: [
      live('wallPaint', 'material', 'interior:finishes'),
      live('floorFinish', 'floor', 'interior:finishes'),
      live('ceilingDesign', 'ceiling', 'tool:ceiling', 'CE'),
    ] },
    { id: 'palette', tools: [
      live('paletteTool', 'palette', 'interior:palette'),
      live('moodBoard', 'export', 'interior:mood'),
    ] },
    modifyPanel,
  ] },
  { id: 'componentsTab', panels: [
    { id: 'components', tools: [
      live('componentsTool', 'room', 'components:open', 'CMP'),
      live('createComponent', 'add', 'studio:open', 'STUDIO'),
      live('sketchComponent', 'add', 'sketch:component', 'SKC'),
      live('furniture', 'sofa', 'components:Furniture'),
      live('curtains', 'curtain', 'components:Interior'),
      live('interiorLighting', 'light', 'components:Lighting'),
    ] },
    modifyPanel,
  ] },
  { id: 'structure', panels: [
    { id: 'structure', tools: [
      live('column', 'column', 'tool:column', 'CL'), live('beam', 'beam', 'tool:beam', 'BM'),
      live('wall', 'wall', 'tool:wall', 'WA'), live('floor', 'floor', 'tool:floor', 'FL'),
      live('level', 'level', 'create:level', 'LV'), live('foundation', 'foundation', 'discipline:foundation'), live('brace', 'brace', 'discipline:brace'),
      live('truss', 'truss', 'discipline:truss_member'),
    ] },
    { id: 'reinforcement', tools: [live('rebar', 'rebar', 'structure:rebar', 'RB')] },
    { id: 'steel', tools: [live('steelSections', 'beam', 'structure:sections'),
      live('steelMember', 'column', 'structure:member', 'SM'),
      live('steelConnection', 'brace', 'structure:connections')] },
    { id: 'analysis', tools: [live('analytical', 'load', 'analysis:open', 'ANL'),
      live('loads', 'load', 'analysis:open'), live('supports', 'foundation', 'analysis:open')] },
    datumPanel, modifyPanel,
  ] },
  { id: 'electrical', panels: [
    { id: 'electrical', tools: [live('cableTrayRun', 'cable', 'mep:cable_tray:electrical', 'CT'),
      live('conduitRun', 'conduit', 'mep:conduit:electrical'), live('device', 'device', 'discipline:electrical_device'),
      live('lighting', 'light', 'discipline:electrical_device'), live('panel', 'panel', 'discipline:electrical_panel')] },
    { id: 'equipment', tools: [planned('elecEquipment', 'panel', 'M9')] },
    { id: 'analysis', tools: [planned('loadCalc', 'load', 'M3/M9'),
      planned('shortCircuit', 'load', 'M3/M9')] },
  ] },
  { id: 'mechanical', panels: [
    { id: 'hvac', tools: [live('ductRun', 'duct', 'mep:duct_rectangular:hvac_supply', 'DU'),
      live('ductReturnRun', 'duct', 'mep:duct_rectangular:hvac_return'),
      live('ductRound', 'ductRound', 'mep:duct_round:hvac_supply'),
      planned('airTerminal', 'duct', 'M9')] },
    { id: 'equipment', tools: [live('mechEquipment', 'equipment', 'discipline:mechanical_equipment')] },
    { id: 'analysis', tools: [planned('heatingLoad', 'load', 'M3/M9')] },
  ] },
  { id: 'plumbing', panels: [
    { id: 'plumbing', tools: [live('pipeRun', 'pipe', 'mep:pipe:domestic_water', 'PI'),
      live('drainageRun', 'pipe', 'mep:pipe:drainage'),
      live('fixture', 'fixture', 'discipline:plumbing_fixture'),
      live('valve', 'valve', 'discipline:valve')] },
    { id: 'equipment', tools: [planned('plumbEquipment', 'panel', 'M9')] },
    { id: 'utilities', tools: [live('drainage', 'pipe', 'mep:network_pipe:drainage'),
      live('sewer', 'pipe', 'mep:network_pipe:drainage')] },
  ] },
  { id: 'mass', panels: [
    { id: 'model', tools: [
      live('massProfile', 'massBox', 'sketch:mass', 'MASS'),
      live('massBox', 'massBox', 'tool:massBox'),
      live('massSphere', 'massSphere', 'tool:massSphere', 'SPHERE'),
      live('massLoft', 'massLoft', 'tool:massLoft', 'LOFT'),
      live('massSweep', 'massSweep', 'tool:massSweep', 'SWEEP'),
      live('pushPull', 'pushPull', 'tool:pushPull', 'PP'),
    ] },
    { id: 'mesh', tools: [
      live('meshProfile', 'meshPlane', 'sketch:mesh', 'MSK'),
      live('meshBox', 'meshBox', 'tool:meshBox', 'MB'),
      live('meshPlane', 'meshPlane', 'tool:meshPlane', 'MP'),
      live('meshCylinder', 'meshCylinder', 'tool:meshCylinder', 'MC'),
    ] },
    modifyPanel,
  ] },
  { id: 'civil', panels: [
    // SA-108: terrain grid + cut/fill datum + boundary all live in
    // the Site panel (core site model), so all three tools open it.
    { id: 'site', tools: [live('terrain', 'terrain', 'site:open'),
      live('grading', 'terrain', 'site:open'),
      live('propertyLine', 'room', 'site:open')] },
    { id: 'transport', tools: [live('road', 'road', 'discipline:road'), planned('bridge', 'bridge', 'M9'),
      planned('tunnel', 'road', 'M9')] },
    { id: 'utilities', tools: [live('drainage', 'pipe', 'discipline:network_pipe:sewer'),
      live('waterNetwork', 'pipe', 'discipline:network_pipe:water'), live('sewer', 'pipe', 'discipline:network_pipe:sewer'),
      live('manhole', 'manhole', 'discipline:manhole')] },
    datumPanel,
  ] },
  { id: 'infrastructure', panels: [
    { id: 'networks', tools: [planned('utilityCorridor', 'cable', 'M9'),
      live('waterNetwork', 'pipe', 'discipline:network_pipe:water'), live('sewer', 'pipe', 'discipline:network_pipe:sewer'),
      live('manhole', 'manhole', 'discipline:manhole')] },
    { id: 'transport', tools: [planned('rail', 'road', 'M9'), planned('bridge', 'bridge', 'M9'),
      planned('tunnel', 'road', 'M9')] },
    { id: 'structure', tools: [planned('dam', 'terrain', 'M9'),
      planned('retaining', 'wall', 'M9'), live('foundation', 'foundation', 'discipline:foundation')] },
  ] },
  { id: 'environment', panels: [
    { id: 'climate', tools: [
      live('sunTool', 'sun', 'env:open', 'ENV'), live('northTool', 'north', 'env:open'),
      live('weatherTool', 'weather', 'env:open'),
    ] },
    { id: 'landscape', tools: [
      live('terrainTool', 'tree', 'env:open'), live('landscapeTool', 'tree', 'components:Landscape'),
    ] },
    modifyPanel,
  ] },
  { id: 'annotate', panels: [
    { id: 'dimension', tools: [live('dimAligned', 'dimension', 'tool:dimension', 'DI'),
      planned('dimLinear', 'dimension', 'M4'), planned('dimAngular', 'dimension', 'M4')] },
    { id: 'detail', tools: [planned('text', 'text', 'M4'), live('tagRoom', 'tag', 'tool:roomTag', 'TG'),
      planned('keynote', 'tag', 'M4'), planned('detailLine', 'dimension', 'M4')] },
    modifyPanel,
  ] },
  { id: 'analysisTab', panels: [
    { id: 'analysis', tools: [
      live('analysisTool', 'load', 'analysis:open', 'ANL'),
      live('loadCasesTool', 'load', 'analysis:open'),
      live('combinationsTool', 'load', 'analysis:open'),
      live('resultsTool', 'schedule', 'analysis:open'),
      live('adkTool', 'schedule', 'adk:open', 'ADK'),
    ] },
    { id: 'structure', tools: [
      live('column', 'column', 'tool:column', 'CL'), live('beam', 'beam', 'tool:beam', 'BM'),
      live('foundation', 'foundation', 'discipline:foundation'),
      live('brace', 'brace', 'discipline:brace'), live('truss', 'truss', 'discipline:truss_member'),
    ] },
    modifyPanel,
  ] },
  { id: 'modifyTab', panels: [modifyPanel] },
  { id: 'materialsTab', panels: [
    { id: 'types', tools: [live('materialsTool', 'material', 'materials:open', 'MAT'),
      live('createMaterial', 'material', 'create:material')] },
  ] },
  { id: 'animationTab', panels: [
    { id: 'animation', tools: [
      live('animationTool', 'play', 'anim:showcase', 'ANIM'),
      live('cameraPathTool', 'film', 'anim:orbit'),
      live('sunAnimTool', 'sun', 'anim:day'),
      live('buildSeqTool', 'buildSeq', 'anim:build'),
      live('doorAnimTool', 'door', 'anim:doors'),
      live('turntableTool', 'rotate', 'anim:turntable'),
      live('exportVideoTool', 'export', 'anim:showcase'),
      live('clientTourTool', 'film', 'tour:export', 'TOUR'),
    ] },
  ] },
  { id: 'ai', panels: [
    { id: 'assistant', tools: [live('aiAssistant', 'ai', 'ai:open', 'AI'),
      live('aiPropose', 'ai', 'ai:propose'),
      live('voiceTool', 'mic', 'voice:open', 'VOICE'),
      live('imageBimTool', 'image', 'ai:image', 'IMG2BIM'),
      live('arTool', 'ar', 'ar:open', 'AR')] },
    { id: 'checks', tools: [planned('codeCheck', 'check', 'M3'),
      live('modelAudit', 'check', 'ai:check')] },
  ] },
  { id: 'manage', panels: [
    { id: 'types', tools: [live('createType', 'type', 'create:type'),
      live('createMaterial', 'material', 'create:material'),
      live('createDefaults', 'defaults', 'create:defaults')] },
    { id: 'settings', tools: [live('language', 'language', 'language'),
      live('units', 'ruler', 'create:units'), live('themeTool', 'settings', 'create:theme'),
      live('customiseTool', 'settings', 'customise:open', 'UI')] },
    { id: 'data', tools: [live('designHistory', 'history', 'sevc:open'), live('projectControls', 'settings', 'controls:open'),
      planned('projectInfo', 'file', 'M5'),
      planned('parameters', 'type', 'M4')] },
    { id: 'ifc', tools: [live('exportIfc', 'export', 'exportIfc'),
      live('importIfc', 'import', 'import:open'),
      live('bcfTool', 'constraint', 'interop:bcf'),
      live('idsTool', 'check', 'interop:ids')] },
  ] },
  { id: 'view', panels: [
    { id: 'create', tools: [
      live('view2d', 'view2d', 'view:2d'), live('view3d', 'view3d', 'view:3d'),
      live('elevation', 'elevation', 'sheets:elevation'),
      live('section', 'section', 'sheets:section'),
      live('schedule', 'schedule', 'sheets:plan'),
      live('sheet', 'sheet', 'sheets:plan', 'SHEET'),
      live('constraintsTool', 'constraint', 'constraints:open', 'CONSTR'),
    ] },
    { id: 'graphics', tools: [
      live('catWalls', 'wall', 'toggle:walls'), live('catFloors', 'floor', 'toggle:floors'),
      live('catColumns', 'column', 'toggle:columns'), live('catBeams', 'beam', 'toggle:beams'),
      live('catOpenings', 'door', 'toggle:openings'), live('catGrids', 'grid', 'toggle:grids'),
      live('themeTool', 'settings', 'create:theme'),
      live('customiseTool', 'settings', 'customise:open', 'UI'),
    ] },
    { id: 'camera', tools: [
      live('cameraOrbit', 'view3d', 'camera:orbit'), live('cameraWalk', 'view3d', 'camera:walk'),
      live('cameraFly', 'view3d', 'camera:fly'), live('arTool', 'ar', 'ar:open', 'AR'),
    ] },
    { id: 'render', tools: [
      live('renderTool', 'view3d', 'render:now'), live('renderSettingsTool', 'settings', 'create:render'),
      live('exportImageTool', 'export', 'render:export'),
    ] },
  ] },
  { id: 'window', panels: [{ id: 'windows', tools: [
    live('reopenPlan', 'view2d', 'window:plan'), live('reopen3d', 'view3d', 'window:3d'),
    live('nextView', 'windowTab', 'window:next'), live('closeView', 'close', 'window:close'),
    live('closeOthers', 'close', 'window:closeOthers'),
  ] }] },
  { id: 'help', panels: [{ id: 'help', tools: [
    live('visitWebsite', 'globe', 'help:website'), live('documentation', 'book', 'help:docs'),
    live('about', 'about', 'help:about'), live('shortcuts', 'keyboard', 'help:shortcuts'),
  ] }] },
  { id: 'flowTab', panels: [
    { id: 'flow', tools: [live('flowTool', 'flow', 'flow:open', 'FLOW')] },
    { id: 'coordination', tools: [live('clashTool', 'clash', 'clash:open', 'CLASH'), live('planningTool', 'schedule', 'planning:open', 'COST')] },
    { id: 'documentation', tools: [
      live('sheetTool', 'sheet', 'sheets:plan', 'SHEET'),
      live('elevation', 'elevation', 'sheets:elevation'),
      live('section', 'section', 'sheets:section'),
      live('scheduleTool', 'schedule', 'sheets:plan'),
      live('constraintsTool', 'constraint', 'constraints:open', 'CONSTR'),
    ] },
    modifyPanel,
  ] },

];

/** Live tools that work without an open project. */
export const NO_PROJECT_ACTIONS = new Set([
  'new', 'open', 'language', 'help:about', 'help:shortcuts', 'help:website', 'help:docs',
  'customise:open',
]);
