// SA-076 strings for dockable panels + Customise dialog (EN base,
// AR mirrors; other locales fall back to English like other panels).
import type { DockZone, PanelId } from './layout';

export interface LayoutStrings {
  customise: string;
  customiseTip: string;
  dragTip: string;
  pin: string;
  unpin: string;
  collapse: string;
  expand: string;
  closePanel: string;
  dockHere: Record<DockZone, string>;
  panels: Record<PanelId, string>;
  presets: string;
  presetDefault: string;
  presetSwapped: string;
  presetFocus: string;
  presetNote: string;
  resetLayout: string;
  resetNote: string;
  panelsSection: string;
  show: string;
  dockPosition: string;
  pinned: string;
  ribbonTabs: string;
  protectedTabNote: string;
  moveUp: string;
  moveDown: string;
  ribbonGroups: string;
  groupsForTab: string;
  allGroupsHidden: string;
  quickAccess: string;
  quickAccessNote: string;
  searchCommands: string;
  done: string;
  layoutHelp: string;
}

const en: LayoutStrings = {
  customise: 'Customise UI',
  customiseTip: 'Customise panels, ribbon tabs/groups and Quick Access',
  dragTip: 'Drag to dock left / right / top / bottom, or drop on the canvas to float',
  pin: 'Pin (always shown)',
  unpin: 'Unpin (auto-hide to an edge tab)',
  collapse: 'Collapse',
  expand: 'Expand',
  closePanel: 'Close panel (reopen in Customise UI)',
  dockHere: {
    left: 'Dock left', right: 'Dock right', top: 'Dock top',
    bottom: 'Dock bottom', float: 'Float here',
  },
  panels: {
    browser: 'Project Browser / Levels',
    properties: 'Properties',
    modify: 'Modify strip',
  },
  presets: 'Layout presets',
  presetDefault: 'Default (Revit-like)',
  presetSwapped: 'Properties left · Browser right',
  presetFocus: 'Focus (canvas max, panels auto-hide)',
  presetNote: 'Presets rearrange the panels only; ribbon and Quick Access choices are kept.',
  resetLayout: 'Reset Layout',
  resetNote: 'Restores the default layout and clears the saved layout in this browser.',
  panelsSection: 'Panels',
  show: 'Show',
  dockPosition: 'Position',
  pinned: 'Pinned',
  ribbonTabs: 'Ribbon tabs (show / hide / reorder)',
  protectedTabNote: 'File, Edit and View stay in the header beside the logo and cannot be hidden, so creating a project is never stranded.',
  moveUp: 'Move earlier',
  moveDown: 'Move later',
  ribbonGroups: 'Ribbon groups',
  groupsForTab: 'Groups in tab',
  allGroupsHidden: 'All groups in this tab are hidden — show one in Customise UI.',
  quickAccess: 'Quick Access favourites',
  quickAccessNote: 'Picked commands appear as icons in the top bar and run the real command.',
  searchCommands: 'Search commands…',
  done: 'Done',
  layoutHelp: 'Drag a panel by its title bar to swap sides, dock it top/bottom, or float it over the canvas. Drag its edge to resize. The pin toggles auto-hide. On narrow screens panels become drawers again; your layout returns on a wide screen.',
};

const ar: LayoutStrings = {
  customise: 'تخصيص الواجهة',
  customiseTip: 'تخصيص اللوحات وتبويبات/مجموعات الشريط والوصول السريع',
  dragTip: 'اسحب للإرساء يسارًا / يمينًا / أعلى / أسفل، أو أفلت فوق مساحة الرسم للتعويم',
  pin: 'تثبيت (يظهر دائمًا)',
  unpin: 'إلغاء التثبيت (إخفاء تلقائي إلى تبويب جانبي)',
  collapse: 'طيّ',
  expand: 'توسيع',
  closePanel: 'إغلاق اللوحة (تُفتح مجددًا من تخصيص الواجهة)',
  dockHere: {
    left: 'إرساء يسارًا', right: 'إرساء يمينًا', top: 'إرساء أعلى',
    bottom: 'إرساء أسفل', float: 'تعويم هنا',
  },
  panels: {
    browser: 'متصفح المشروع / المستويات',
    properties: 'الخصائص',
    modify: 'شريط التعديل',
  },
  presets: 'تخطيطات جاهزة',
  presetDefault: 'الافتراضي (مثل ريفيت)',
  presetSwapped: 'الخصائص يسارًا · المتصفح يمينًا',
  presetFocus: 'تركيز (أكبر مساحة رسم، إخفاء تلقائي للوحات)',
  presetNote: 'التخطيطات الجاهزة تعيد ترتيب اللوحات فقط؛ اختيارات الشريط والوصول السريع تبقى.',
  resetLayout: 'إعادة تعيين التخطيط',
  resetNote: 'يعيد التخطيط الافتراضي ويمسح التخطيط المحفوظ في هذا المتصفح.',
  panelsSection: 'اللوحات',
  show: 'إظهار',
  dockPosition: 'الموضع',
  pinned: 'مثبّتة',
  ribbonTabs: 'تبويبات الشريط (إظهار / إخفاء / إعادة ترتيب)',
  protectedTabNote: 'تبقى «ملف» و«تحرير» و«عرض» في الترويسة بجانب الشعار ولا يمكن إخفاؤها، حتى لا يتعطّل إنشاء مشروع أبدًا.',
  moveUp: 'تقديم',
  moveDown: 'تأخير',
  ribbonGroups: 'مجموعات الشريط',
  groupsForTab: 'مجموعات التبويب',
  allGroupsHidden: 'كل مجموعات هذا التبويب مخفية — أظهر واحدة من تخصيص الواجهة.',
  quickAccess: 'مفضّلة الوصول السريع',
  quickAccessNote: 'تظهر الأوامر المختارة أيقوناتٍ في الشريط العلوي وتشغّل الأمر الحقيقي.',
  searchCommands: 'ابحث عن أمر…',
  done: 'تم',
  layoutHelp: 'اسحب أي لوحة من شريط عنوانها لتبديل جهتها أو إرسائها أعلى/أسفل أو تعويمها فوق مساحة الرسم. اسحب حافتها لتغيير حجمها. زر الدبوس يبدّل الإخفاء التلقائي. على الشاشات الضيقة تعود اللوحات أدراجًا، ويعود تخطيطك على الشاشة الواسعة.',
};

export const layoutStrings = (lang: string): LayoutStrings =>
  (lang === 'ar' ? ar : en);
