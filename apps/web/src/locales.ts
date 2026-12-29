// SA-021 many-language chrome: EN/AR are complete; other locales are
// best-effort translations of the shell/ribbon/core-tool strings with
// English fallback for anything missing (deep-merged in i18n.ts and
// shell/i18n-shell.ts). RTL: ar, fa, ur, he.
export type Lang =
  | 'en' | 'ar' | 'es' | 'fr' | 'de' | 'pt' | 'it' | 'ru' | 'tr' | 'fa'
  | 'ur' | 'hi' | 'zh' | 'ja' | 'ko' | 'he' | 'nl' | 'pl' | 'id' | 'vi';

export const LOCALES: { code: Lang; native: string; rtl?: boolean }[] = [
  { code: 'en', native: 'English' },
  { code: 'ar', native: 'العربية', rtl: true },
  { code: 'es', native: 'Español' },
  { code: 'fr', native: 'Français' },
  { code: 'de', native: 'Deutsch' },
  { code: 'pt', native: 'Português' },
  { code: 'it', native: 'Italiano' },
  { code: 'ru', native: 'Русский' },
  { code: 'tr', native: 'Türkçe' },
  { code: 'fa', native: 'فارسی', rtl: true },
  { code: 'ur', native: 'اردو', rtl: true },
  { code: 'hi', native: 'हिन्दी' },
  { code: 'zh', native: '中文' },
  { code: 'ja', native: '日本語' },
  { code: 'ko', native: '한국어' },
  { code: 'he', native: 'עברית', rtl: true },
  { code: 'nl', native: 'Nederlands' },
  { code: 'pl', native: 'Polski' },
  { code: 'id', native: 'Bahasa Indonesia' },
  { code: 'vi', native: 'Tiếng Việt' },
];
export const isRtl = (lang: Lang): boolean =>
  LOCALES.some((l) => l.code === lang && l.rtl);
export const isLang = (v: string | null): v is Lang =>
  LOCALES.some((l) => l.code === v);

// Compact translation tables. TABS order: file edit architecture
// structure civil infrastructure electrical mechanical plumbing
// annotate view window manage ai help.
const TAB_KEYS = ['file', 'edit', 'architecture', 'structure', 'civil',
  'infrastructure', 'electrical', 'mechanical', 'plumbing', 'annotate',
  'view', 'window', 'manage', 'ai', 'help'] as const;
// TOOLS order: new open save export import undo redo select delete move
// copy wall floor column beam door window level grid dimAligned view2d
// view3d pan roof stair room text tag schedule sheet elevation section
const TOOL_KEYS = ['new', 'open', 'save', 'export', 'import', 'undo', 'redo',
  'select', 'delete', 'move', 'copy', 'wall', 'floor', 'column', 'beam',
  'door', 'window', 'level', 'grid', 'dimAligned', 'view2d', 'view3d',
  'pan', 'roof', 'stair', 'room', 'text', 'tag', 'schedule', 'sheet',
  'elevation', 'section'] as const;
// LABELS order: browser properties views floorPlans views3d schedules
// sheets families materials levelsGrids elementsNode searchBrowser
// selection none revision zoom close cancel create name scale homeView
// annotations noProject planned needProject
const LABEL_KEYS = ['browser', 'properties', 'views', 'floorPlans', 'views3d',
  'schedules', 'sheets', 'families', 'materials', 'levelsGrids',
  'elementsNode', 'searchBrowser', 'selection', 'none', 'revision', 'zoom',
  'close', 'cancel', 'create', 'name', 'scale', 'homeView', 'annotations',
  'noProject', 'planned', 'needProject'] as const;

type Row = { tabs: string[]; tools: string[]; labels: string[] };
const ROWS: Partial<Record<Lang, Row>> = {
  es: {
    tabs: ['Archivo', 'Editar', 'Arquitectura', 'Estructura', 'Civil', 'Infraestructura', 'Eléctrica', 'Mecánica', 'Fontanería', 'Anotar', 'Vista', 'Ventana', 'Gestionar', 'IA', 'Ayuda'],
    tools: ['Proyecto nuevo', 'Abrir proyecto…', 'Guardar', 'Exportar', 'Importar', 'Deshacer', 'Rehacer', 'Seleccionar', 'Eliminar', 'Mover', 'Copiar', 'Muro', 'Forjado', 'Pilar', 'Viga', 'Puerta', 'Ventana', 'Nivel', 'Eje', 'Cota alineada', 'Planta', 'Vista 3D', 'Desplazar', 'Cubierta', 'Escalera', 'Habitación', 'Texto', 'Etiqueta', 'Tabla', 'Plano', 'Alzado', 'Sección'],
    labels: ['Explorador del proyecto', 'Propiedades', 'Vistas', 'Plantas', 'Vistas 3D', 'Tablas', 'Planos', 'Familias', 'Materiales', 'Niveles y ejes', 'Elementos', 'Buscar…', 'Selección', 'ninguna', 'Revisión', 'Zoom', 'Cerrar', 'Cancelar', 'Crear', 'Nombre', 'Escala', 'Inicio', 'Anotaciones', 'Sin proyecto abierto.', 'Planificado — {milestone}. Aún no implementado.', 'Cree o abra un proyecto primero.'],
  },
  fr: {
    tabs: ['Fichier', 'Modifier', 'Architecture', 'Structure', 'Génie civil', 'Infrastructure', 'Électricité', 'Mécanique', 'Plomberie', 'Annoter', 'Vue', 'Fenêtre', 'Gérer', 'IA', 'Aide'],
    tools: ['Nouveau projet', 'Ouvrir un projet…', 'Enregistrer', 'Exporter', 'Importer', 'Annuler', 'Rétablir', 'Sélectionner', 'Supprimer', 'Déplacer', 'Copier', 'Mur', 'Dalle', 'Poteau', 'Poutre', 'Porte', 'Fenêtre', 'Niveau', 'Quadrillage', 'Cotation alignée', 'Plan', 'Vue 3D', 'Panoramique', 'Toit', 'Escalier', 'Pièce', 'Texte', 'Étiquette', 'Nomenclature', 'Feuille', 'Élévation', 'Coupe'],
    labels: ['Arborescence du projet', 'Propriétés', 'Vues', 'Plans', 'Vues 3D', 'Nomenclatures', 'Feuilles', 'Familles', 'Matériaux', 'Niveaux et quadrillages', 'Éléments', 'Rechercher…', 'Sélection', 'aucune', 'Révision', 'Zoom', 'Fermer', 'Annuler', 'Créer', 'Nom', 'Échelle', 'Accueil', 'Annotations', 'Aucun projet ouvert.', 'Prévu — {milestone}. Pas encore implémenté.', "Créez ou ouvrez d'abord un projet."],
  },
  de: {
    tabs: ['Datei', 'Bearbeiten', 'Architektur', 'Tragwerk', 'Bauwesen', 'Infrastruktur', 'Elektro', 'Mechanik', 'Sanitär', 'Beschriften', 'Ansicht', 'Fenster', 'Verwalten', 'KI', 'Hilfe'],
    tools: ['Neues Projekt', 'Projekt öffnen…', 'Speichern', 'Exportieren', 'Importieren', 'Rückgängig', 'Wiederholen', 'Auswählen', 'Löschen', 'Verschieben', 'Kopieren', 'Wand', 'Decke', 'Stütze', 'Träger', 'Tür', 'Fenster', 'Ebene', 'Raster', 'Ausgerichtete Bemaßung', 'Grundriss', '3D-Ansicht', 'Schwenken', 'Dach', 'Treppe', 'Raum', 'Text', 'Beschriftung', 'Liste', 'Plan', 'Ansicht', 'Schnitt'],
    labels: ['Projektbrowser', 'Eigenschaften', 'Ansichten', 'Grundrisse', '3D-Ansichten', 'Listen', 'Pläne', 'Familien', 'Materialien', 'Ebenen und Raster', 'Elemente', 'Suchen…', 'Auswahl', 'keine', 'Revision', 'Zoom', 'Schließen', 'Abbrechen', 'Erstellen', 'Name', 'Maßstab', 'Start', 'Beschriftungen', 'Kein Projekt geöffnet.', 'Geplant — {milestone}. Noch nicht umgesetzt.', 'Erstellen oder öffnen Sie zuerst ein Projekt.'],
  },
  pt: {
    tabs: ['Arquivo', 'Editar', 'Arquitetura', 'Estrutura', 'Civil', 'Infraestrutura', 'Elétrica', 'Mecânica', 'Hidráulica', 'Anotar', 'Vista', 'Janela', 'Gerenciar', 'IA', 'Ajuda'],
    tools: ['Novo projeto', 'Abrir projeto…', 'Salvar', 'Exportar', 'Importar', 'Desfazer', 'Refazer', 'Selecionar', 'Excluir', 'Mover', 'Copiar', 'Parede', 'Laje', 'Pilar', 'Viga', 'Porta', 'Janela', 'Nível', 'Eixo', 'Cota alinhada', 'Planta', 'Vista 3D', 'Deslocar', 'Telhado', 'Escada', 'Ambiente', 'Texto', 'Rótulo', 'Tabela', 'Folha', 'Elevação', 'Corte'],
    labels: ['Navegador do projeto', 'Propriedades', 'Vistas', 'Plantas', 'Vistas 3D', 'Tabelas', 'Folhas', 'Famílias', 'Materiais', 'Níveis e eixos', 'Elementos', 'Pesquisar…', 'Seleção', 'nenhuma', 'Revisão', 'Zoom', 'Fechar', 'Cancelar', 'Criar', 'Nome', 'Escala', 'Início', 'Anotações', 'Nenhum projeto aberto.', 'Planejado — {milestone}. Ainda não implementado.', 'Crie ou abra um projeto primeiro.'],
  },
  it: {
    tabs: ['File', 'Modifica', 'Architettura', 'Struttura', 'Civile', 'Infrastrutture', 'Elettrico', 'Meccanico', 'Idraulico', 'Annota', 'Vista', 'Finestra', 'Gestisci', 'IA', 'Guida'],
    tools: ['Nuovo progetto', 'Apri progetto…', 'Salva', 'Esporta', 'Importa', 'Annulla', 'Ripeti', 'Seleziona', 'Elimina', 'Sposta', 'Copia', 'Muro', 'Solaio', 'Pilastro', 'Trave', 'Porta', 'Finestra', 'Livello', 'Griglia', 'Quota allineata', 'Pianta', 'Vista 3D', 'Panoramica', 'Tetto', 'Scala', 'Locale', 'Testo', 'Etichetta', 'Abaco', 'Tavola', 'Prospetto', 'Sezione'],
    labels: ['Browser di progetto', 'Proprietà', 'Viste', 'Piante', 'Viste 3D', 'Abachi', 'Tavole', 'Famiglie', 'Materiali', 'Livelli e griglie', 'Elementi', 'Cerca…', 'Selezione', 'nessuna', 'Revisione', 'Zoom', 'Chiudi', 'Annulla', 'Crea', 'Nome', 'Scala', 'Home', 'Annotazioni', 'Nessun progetto aperto.', 'Pianificato — {milestone}. Non ancora implementato.', 'Crea o apri prima un progetto.'],
  },
  ru: {
    tabs: ['Файл', 'Правка', 'Архитектура', 'Конструкции', 'Гражданское', 'Инфраструктура', 'Электрика', 'Механика', 'Сантехника', 'Аннотации', 'Вид', 'Окно', 'Управление', 'ИИ', 'Справка'],
    tools: ['Новый проект', 'Открыть проект…', 'Сохранить', 'Экспорт', 'Импорт', 'Отменить', 'Повторить', 'Выбрать', 'Удалить', 'Переместить', 'Копировать', 'Стена', 'Перекрытие', 'Колонна', 'Балка', 'Дверь', 'Окно', 'Уровень', 'Ось', 'Выровненный размер', 'План', '3D-вид', 'Панорама', 'Крыша', 'Лестница', 'Помещение', 'Текст', 'Марка', 'Ведомость', 'Лист', 'Фасад', 'Разрез'],
    labels: ['Диспетчер проекта', 'Свойства', 'Виды', 'Планы', '3D-виды', 'Ведомости', 'Листы', 'Семейства', 'Материалы', 'Уровни и оси', 'Элементы', 'Поиск…', 'Выбор', 'нет', 'Ревизия', 'Масштаб вида', 'Закрыть', 'Отмена', 'Создать', 'Имя', 'Масштаб', 'Главная', 'Аннотации', 'Проект не открыт.', 'Запланировано — {milestone}. Ещё не реализовано.', 'Сначала создайте или откройте проект.'],
  },
  tr: {
    tabs: ['Dosya', 'Düzenle', 'Mimari', 'Taşıyıcı', 'İnşaat', 'Altyapı', 'Elektrik', 'Mekanik', 'Tesisat', 'Açıklama', 'Görünüm', 'Pencere', 'Yönet', 'YZ', 'Yardım'],
    tools: ['Yeni Proje', 'Proje Aç…', 'Kaydet', 'Dışa Aktar', 'İçe Aktar', 'Geri Al', 'Yinele', 'Seç', 'Sil', 'Taşı', 'Kopyala', 'Duvar', 'Döşeme', 'Kolon', 'Kiriş', 'Kapı', 'Pencere', 'Kot', 'Aks', 'Hizalı Ölçü', 'Plan', '3D Görünüm', 'Kaydır', 'Çatı', 'Merdiven', 'Oda', 'Metin', 'Etiket', 'Metraj', 'Pafta', 'Görünüş', 'Kesit'],
    labels: ['Proje Tarayıcısı', 'Özellikler', 'Görünümler', 'Planlar', '3D Görünümler', 'Metrajlar', 'Paftalar', 'Aileler', 'Malzemeler', 'Kotlar ve Akslar', 'Öğeler', 'Ara…', 'Seçim', 'yok', 'Revizyon', 'Yakınlaştır', 'Kapat', 'İptal', 'Oluştur', 'Ad', 'Ölçek', 'Ana Sayfa', 'Açıklamalar', 'Açık proje yok.', 'Planlandı — {milestone}. Henüz uygulanmadı.', 'Önce bir proje oluşturun veya açın.'],
  },
  fa: {
    tabs: ['پرونده', 'ویرایش', 'معماری', 'سازه', 'عمران', 'زیرساخت', 'برق', 'مکانیک', 'لوله‌کشی', 'حاشیه‌نویسی', 'نما', 'پنجره', 'مدیریت', 'هوش مصنوعی', 'راهنما'],
    tools: ['پروژه جدید', 'باز کردن پروژه…', 'ذخیره', 'خروجی', 'ورودی', 'واگرد', 'از نو', 'انتخاب', 'حذف', 'جابه‌جایی', 'کپی', 'دیوار', 'سقف', 'ستون', 'تیر', 'در', 'پنجره', 'تراز', 'محور', 'اندازه هم‌تراز', 'پلان', 'نمای سه‌بعدی', 'حرکت', 'بام', 'پله', 'اتاق', 'متن', 'برچسب', 'جدول', 'شیت', 'نما', 'برش'],
    labels: ['مرورگر پروژه', 'ویژگی‌ها', 'نماها', 'پلان‌ها', 'نماهای سه‌بعدی', 'جدول‌ها', 'شیت‌ها', 'خانواده‌ها', 'مصالح', 'ترازها و محورها', 'عناصر', 'جستجو…', 'انتخاب', 'هیچ', 'بازبینی', 'بزرگ‌نمایی', 'بستن', 'لغو', 'ایجاد', 'نام', 'مقیاس', 'خانه', 'حاشیه‌نویسی', 'پروژه‌ای باز نیست.', 'برنامه‌ریزی‌شده — {milestone}. هنوز پیاده نشده است.', 'نخست پروژه‌ای بسازید یا باز کنید.'],
  },
  ur: {
    tabs: ['فائل', 'ترمیم', 'معماری', 'ڈھانچہ', 'سول', 'بنیادی ڈھانچہ', 'بجلی', 'میکانیکل', 'پلمبنگ', 'تشریح', 'منظر', 'کھڑکی', 'انتظام', 'AI', 'مدد'],
    tools: ['نیا منصوبہ', 'منصوبہ کھولیں…', 'محفوظ کریں', 'برآمد', 'درآمد', 'واپس', 'دوبارہ', 'منتخب کریں', 'حذف', 'منتقل کریں', 'نقل', 'دیوار', 'فرش', 'ستون', 'شہتیر', 'دروازہ', 'کھڑکی', 'سطح', 'محور', 'ہم صف پیمائش', 'پلان', '3D منظر', 'حرکت', 'چھت', 'سیڑھی', 'کمرہ', 'متن', 'ٹیگ', 'جدول', 'شیٹ', 'بلندی', 'قطع'],
    labels: ['منصوبہ براؤزر', 'خصوصیات', 'مناظر', 'پلان', '3D مناظر', 'جدول', 'شیٹ', 'خاندان', 'مواد', 'سطوح اور محور', 'عناصر', 'تلاش…', 'انتخاب', 'کوئی نہیں', 'نظرثانی', 'زوم', 'بند کریں', 'منسوخ', 'بنائیں', 'نام', 'پیمانہ', 'ہوم', 'تشریحات', 'کوئی منصوبہ کھلا نہیں۔', 'منصوبہ بند — {milestone}۔ ابھی نافذ نہیں۔', 'پہلے منصوبہ بنائیں یا کھولیں۔'],
  },
  hi: {
    tabs: ['फ़ाइल', 'संपादित करें', 'वास्तुकला', 'संरचना', 'सिविल', 'अवसंरचना', 'विद्युत', 'यांत्रिक', 'प्लंबिंग', 'टिप्पणी', 'दृश्य', 'विंडो', 'प्रबंधन', 'AI', 'सहायता'],
    tools: ['नया प्रोजेक्ट', 'प्रोजेक्ट खोलें…', 'सहेजें', 'निर्यात', 'आयात', 'पूर्ववत', 'फिर करें', 'चुनें', 'हटाएं', 'स्थानांतरित करें', 'कॉपी', 'दीवार', 'फ़र्श', 'स्तंभ', 'बीम', 'दरवाज़ा', 'खिड़की', 'स्तर', 'ग्रिड', 'संरेखित माप', 'प्लान', '3D दृश्य', 'पैन', 'छत', 'सीढ़ी', 'कमरा', 'पाठ', 'टैग', 'अनुसूची', 'शीट', 'ऊंचाई', 'खंड'],
    labels: ['प्रोजेक्ट ब्राउज़र', 'गुण', 'दृश्य', 'प्लान', '3D दृश्य', 'अनुसूचियाँ', 'शीट', 'परिवार', 'सामग्री', 'स्तर और ग्रिड', 'तत्व', 'खोजें…', 'चयन', 'कोई नहीं', 'संशोधन', 'ज़ूम', 'बंद करें', 'रद्द करें', 'बनाएं', 'नाम', 'पैमाना', 'होम', 'टिप्पणियाँ', 'कोई प्रोजेक्ट खुला नहीं है।', 'नियोजित — {milestone}। अभी लागू नहीं।', 'पहले प्रोजेक्ट बनाएं या खोलें।'],
  },
  zh: {
    tabs: ['文件', '编辑', '建筑', '结构', '土木', '基础设施', '电气', '机械', '管道', '注释', '视图', '窗口', '管理', 'AI', '帮助'],
    tools: ['新建项目', '打开项目…', '保存', '导出', '导入', '撤销', '重做', '选择', '删除', '移动', '复制', '墙', '楼板', '柱', '梁', '门', '窗', '标高', '轴网', '对齐尺寸', '平面', '3D 视图', '平移', '屋顶', '楼梯', '房间', '文字', '标记', '明细表', '图纸', '立面', '剖面'],
    labels: ['项目浏览器', '属性', '视图', '平面图', '3D 视图', '明细表', '图纸', '族', '材质', '标高和轴网', '图元', '搜索…', '选择', '无', '版本', '缩放', '关闭', '取消', '创建', '名称', '比例', '主页', '注释', '未打开项目。', '计划中 — {milestone}。尚未实现。', '请先创建或打开项目。'],
  },
  ja: {
    tabs: ['ファイル', '編集', '建築', '構造', '土木', 'インフラ', '電気', '機械', '配管', '注釈', '表示', 'ウィンドウ', '管理', 'AI', 'ヘルプ'],
    tools: ['新規プロジェクト', 'プロジェクトを開く…', '保存', '書き出し', '読み込み', '元に戻す', 'やり直し', '選択', '削除', '移動', 'コピー', '壁', '床', '柱', '梁', 'ドア', '窓', 'レベル', 'グリッド', '平行寸法', '平面図', '3Dビュー', 'パン', '屋根', '階段', '部屋', 'テキスト', 'タグ', '集計表', 'シート', '立面図', '断面図'],
    labels: ['プロジェクトブラウザ', 'プロパティ', 'ビュー', '平面図', '3Dビュー', '集計表', 'シート', 'ファミリ', 'マテリアル', 'レベルとグリッド', '要素', '検索…', '選択', 'なし', 'リビジョン', 'ズーム', '閉じる', 'キャンセル', '作成', '名前', '縮尺', 'ホーム', '注釈', 'プロジェクトが開かれていません。', '計画中 — {milestone}。未実装です。', 'まずプロジェクトを作成または開いてください。'],
  },
  ko: {
    tabs: ['파일', '편집', '건축', '구조', '토목', '인프라', '전기', '기계', '배관', '주석', '보기', '창', '관리', 'AI', '도움말'],
    tools: ['새 프로젝트', '프로젝트 열기…', '저장', '내보내기', '가져오기', '실행 취소', '다시 실행', '선택', '삭제', '이동', '복사', '벽', '바닥', '기둥', '보', '문', '창', '레벨', '그리드', '정렬 치수', '평면도', '3D 뷰', '이동', '지붕', '계단', '방', '텍스트', '태그', '일람표', '시트', '입면도', '단면도'],
    labels: ['프로젝트 브라우저', '속성', '뷰', '평면도', '3D 뷰', '일람표', '시트', '패밀리', '재료', '레벨 및 그리드', '요소', '검색…', '선택', '없음', '리비전', '줌', '닫기', '취소', '만들기', '이름', '축척', '홈', '주석', '열린 프로젝트가 없습니다.', '계획됨 — {milestone}. 아직 구현되지 않았습니다.', '먼저 프로젝트를 만들거나 여세요.'],
  },
  he: {
    tabs: ['קובץ', 'עריכה', 'אדריכלות', 'קונסטרוקציה', 'הנדסה אזרחית', 'תשתיות', 'חשמל', 'מכניקה', 'אינסטלציה', 'הערות', 'תצוגה', 'חלון', 'ניהול', 'AI', 'עזרה'],
    tools: ['פרויקט חדש', 'פתח פרויקט…', 'שמור', 'ייצוא', 'ייבוא', 'בטל', 'בצע שוב', 'בחר', 'מחק', 'הזז', 'העתק', 'קיר', 'רצפה', 'עמוד', 'קורה', 'דלת', 'חלון', 'מפלס', 'ציר', 'מידה מיושרת', 'תכנית', 'תצוגת 3D', 'הזזה', 'גג', 'מדרגות', 'חדר', 'טקסט', 'תגית', 'טבלה', 'גיליון', 'חזית', 'חתך'],
    labels: ['דפדפן פרויקט', 'מאפיינים', 'תצוגות', 'תכניות', 'תצוגות 3D', 'טבלאות', 'גיליונות', 'משפחות', 'חומרים', 'מפלסים וצירים', 'אלמנטים', 'חיפוש…', 'בחירה', 'אין', 'מהדורה', 'זום', 'סגור', 'בטל', 'צור', 'שם', 'קנה מידה', 'בית', 'הערות', 'אין פרויקט פתוח.', 'מתוכנן — {milestone}. טרם מומש.', 'צור או פתח פרויקט תחילה.'],
  },
  nl: {
    tabs: ['Bestand', 'Bewerken', 'Architectuur', 'Constructie', 'Civiel', 'Infrastructuur', 'Elektra', 'Mechanisch', 'Sanitair', 'Annoteren', 'Beeld', 'Venster', 'Beheren', 'AI', 'Help'],
    tools: ['Nieuw project', 'Project openen…', 'Opslaan', 'Exporteren', 'Importeren', 'Ongedaan maken', 'Opnieuw', 'Selecteren', 'Verwijderen', 'Verplaatsen', 'Kopiëren', 'Wand', 'Vloer', 'Kolom', 'Balk', 'Deur', 'Raam', 'Niveau', 'Raster', 'Uitgelijnde maat', 'Plattegrond', '3D-beeld', 'Pannen', 'Dak', 'Trap', 'Ruimte', 'Tekst', 'Label', 'Staat', 'Blad', 'Gevel', 'Doorsnede'],
    labels: ['Projectbrowser', 'Eigenschappen', 'Beelden', 'Plattegronden', '3D-beelden', 'Staten', 'Bladen', 'Componenten & typen', 'Materialen', 'Niveaus en rasters', 'Elementen', 'Zoeken…', 'Selectie', 'geen', 'Revisie', 'Zoom', 'Sluiten', 'Annuleren', 'Maken', 'Naam', 'Schaal', 'Home', 'Annotaties', 'Geen project geopend.', 'Gepland — {milestone}. Nog niet geïmplementeerd.', 'Maak of open eerst een project.'],
  },
  pl: {
    tabs: ['Plik', 'Edycja', 'Architektura', 'Konstrukcja', 'Budownictwo', 'Infrastruktura', 'Elektryka', 'Mechanika', 'Hydraulika', 'Opis', 'Widok', 'Okno', 'Zarządzaj', 'AI', 'Pomoc'],
    tools: ['Nowy projekt', 'Otwórz projekt…', 'Zapisz', 'Eksportuj', 'Importuj', 'Cofnij', 'Ponów', 'Wybierz', 'Usuń', 'Przenieś', 'Kopiuj', 'Ściana', 'Strop', 'Słup', 'Belka', 'Drzwi', 'Okno', 'Poziom', 'Oś', 'Wymiar wyrównany', 'Rzut', 'Widok 3D', 'Przesuń', 'Dach', 'Schody', 'Pomieszczenie', 'Tekst', 'Znacznik', 'Zestawienie', 'Arkusz', 'Elewacja', 'Przekrój'],
    labels: ['Przeglądarka projektu', 'Właściwości', 'Widoki', 'Rzuty', 'Widoki 3D', 'Zestawienia', 'Arkusze', 'Rodziny', 'Materiały', 'Poziomy i osie', 'Elementy', 'Szukaj…', 'Wybór', 'brak', 'Rewizja', 'Zoom', 'Zamknij', 'Anuluj', 'Utwórz', 'Nazwa', 'Skala', 'Start', 'Adnotacje', 'Brak otwartego projektu.', 'Planowane — {milestone}. Jeszcze nie wdrożono.', 'Najpierw utwórz lub otwórz projekt.'],
  },
  id: {
    tabs: ['Berkas', 'Edit', 'Arsitektur', 'Struktur', 'Sipil', 'Infrastruktur', 'Elektrikal', 'Mekanikal', 'Plumbing', 'Anotasi', 'Tampilan', 'Jendela', 'Kelola', 'AI', 'Bantuan'],
    tools: ['Proyek Baru', 'Buka Proyek…', 'Simpan', 'Ekspor', 'Impor', 'Urungkan', 'Ulangi', 'Pilih', 'Hapus', 'Pindah', 'Salin', 'Dinding', 'Lantai', 'Kolom', 'Balok', 'Pintu', 'Jendela', 'Level', 'Grid', 'Dimensi Sejajar', 'Denah', 'Tampilan 3D', 'Geser', 'Atap', 'Tangga', 'Ruang', 'Teks', 'Tag', 'Jadwal', 'Lembar', 'Tampak', 'Potongan'],
    labels: ['Penjelajah Proyek', 'Properti', 'Tampilan', 'Denah', 'Tampilan 3D', 'Jadwal', 'Lembar', 'Famili', 'Material', 'Level & Grid', 'Elemen', 'Cari…', 'Pilihan', 'tidak ada', 'Revisi', 'Zoom', 'Tutup', 'Batal', 'Buat', 'Nama', 'Skala', 'Beranda', 'Anotasi', 'Tidak ada proyek terbuka.', 'Direncanakan — {milestone}. Belum diterapkan.', 'Buat atau buka proyek terlebih dahulu.'],
  },
  vi: {
    tabs: ['Tệp', 'Sửa', 'Kiến trúc', 'Kết cấu', 'Dân dụng', 'Hạ tầng', 'Điện', 'Cơ khí', 'Cấp thoát nước', 'Chú thích', 'Chế độ xem', 'Cửa sổ', 'Quản lý', 'AI', 'Trợ giúp'],
    tools: ['Dự án mới', 'Mở dự án…', 'Lưu', 'Xuất', 'Nhập', 'Hoàn tác', 'Làm lại', 'Chọn', 'Xóa', 'Di chuyển', 'Sao chép', 'Tường', 'Sàn', 'Cột', 'Dầm', 'Cửa', 'Cửa sổ', 'Cao độ', 'Lưới trục', 'Kích thước thẳng hàng', 'Mặt bằng', 'Xem 3D', 'Kéo', 'Mái', 'Cầu thang', 'Phòng', 'Văn bản', 'Nhãn', 'Bảng thống kê', 'Bản vẽ', 'Mặt đứng', 'Mặt cắt'],
    labels: ['Trình duyệt dự án', 'Thuộc tính', 'Chế độ xem', 'Mặt bằng', 'Xem 3D', 'Bảng thống kê', 'Bản vẽ', 'Họ', 'Vật liệu', 'Cao độ & lưới trục', 'Phần tử', 'Tìm…', 'Lựa chọn', 'không', 'Phiên bản', 'Thu phóng', 'Đóng', 'Hủy', 'Tạo', 'Tên', 'Tỷ lệ', 'Trang chủ', 'Chú thích', 'Chưa mở dự án.', 'Đã lên kế hoạch — {milestone}. Chưa triển khai.', 'Hãy tạo hoặc mở dự án trước.'],
  },
};

function zip<K extends string>(keys: readonly K[], values: string[]): Record<string, string> {
  const out: Record<string, string> = {};
  keys.forEach((k, i) => { if (values[i]) out[k] = values[i]; });
  return out;
}

/** Shell-string overrides for a locale ({} for en/ar, which are complete). */
export function shellOverrides(lang: Lang): Record<string, unknown> {
  const row = ROWS[lang];
  if (!row) return {};
  return {
    tabs: zip(TAB_KEYS, row.tabs),
    tools: zip(TOOL_KEYS, row.tools),
    ...zip(LABEL_KEYS, row.labels),
  };
}

/** Core-string overrides: tool labels + kinds from the same tables. */
export function stringsOverrides(lang: Lang): Record<string, unknown> {
  const row = ROWS[lang];
  if (!row) return {};
  const tools = zip(TOOL_KEYS, row.tools);
  const labels = zip(LABEL_KEYS, row.labels);
  return {
    projectName: labels.name,
    quantities: labels.schedules,
    toolsList: {
      select: { label: tools.select }, move: { label: tools.move },
      copy: { label: tools.copy }, wall: { label: tools.wall },
      door: { label: tools.door }, window: { label: tools.window },
      column: { label: tools.column }, floor: { label: tools.floor },
      beam: { label: tools.beam }, pan: { label: tools.pan },
      dimension: { label: tools.dimAligned }, grid: { label: tools.grid },
    },
    kinds: {
      wall: tools.wall, floor: tools.floor, column: tools.column,
      beam: tools.beam, door: tools.door, window: tools.window,
    },
  };
}

/** Deep-merge locale overrides over the English base (fallback). */
export function deepMerge<T>(base: T, over: Record<string, unknown>): T {
  if (!over || typeof over !== 'object') return base;
  const out: Record<string, unknown> = { ...(base as Record<string, unknown>) };
  for (const [key, value] of Object.entries(over)) {
    const current = out[key];
    out[key] = value && typeof value === 'object' && !Array.isArray(value)
      && current && typeof current === 'object' && !Array.isArray(current)
      ? deepMerge(current, value as Record<string, unknown>)
      : value;
  }
  return out as T;
}
