import { useEffect, useMemo, useRef, useState } from 'preact/hooks';
import { api, pickFolder, pickSavePath } from './api';
import { BlockbenchDialog } from './BlockbenchDialog';
import { SkeletonDialog } from './SkeletonDialog';
import { FileSkeletonDialog } from './FileSkeletonDialog';
import { IgnoredDialog } from './IgnoredDialog';
import { ContextMenu, type MenuItem } from './ContextMenu';
import { SplitDialog } from './SplitDialog';
import { FixesDialog } from './FixesDialog';
import { Dock } from './Dock';
import { arrange, loadPrefs, type DockItem, type DockPrefs } from './dockState';
import { DocsDialog } from './DocsDialog';
import { GameLogDialog } from './GameLogDialog';
import { HistoryDialog } from './HistoryDialog';
import { ImportDialog } from './ImportDialog';
import { ScopeDialog } from './ScopeDialog';
import { Dialog as Modal, Confirm, ImportReport, NewFileDialog, Prompt, QuickOpen } from './Dialogs';
import * as ide from './editor';
import { FileIcon } from './icons';
import { GirlForm } from './GirlForm';
import { DialogueForm } from './DialogueForm';
import { SocialForm } from './SocialForm';
import { WearerForm } from './WearerForm';
import { ImageView } from './ImageView';
import { TraitForm } from './TraitForm';
import { LayoutSettingsForm, SceneForm } from './SceneForm';
import { PartForm, SkeletonForm } from './SkeletonForms';
import { Viewer } from './viewer/Viewer';
import { messageOf, notify } from './notify';
import { Problems } from './Problems';
import { SimView } from './sim/SimView';
import { MarketPage } from './market/MarketPage';
import { ExportDialog } from './market/ExportDialog';
import { IconButton, ToolIcon } from './toolicons';
import { getSettings, onSettings } from './settings';
import { SettingsDialog } from './SettingsDialog';
import { SearchDialog } from './SearchDialog';
import { Splitter } from './Splitter';
import { Tour } from './Tour';
import { ALL_TOURS, markTours, tourSeen } from './tourState';
import { workspaceSteps } from './tourSteps';
import { collect, hasFiles } from './dropped';
import { Tree } from './Tree';
import type { Diagnostic, DragRecord, Entry, FileKind, ImportResult, JournalApplied, Opened, Reference } from './types';
import { UndoHistoryDialog } from './UndoHistoryDialog';

interface Tab {
  rel: string;
  kind: FileKind;
  view: 'text' | 'image' | 'binary' | 'big' | 'viewer' | 'sim' | 'market';
  dirty: boolean;
  image?: string;
  size?: number;
}

type Dialog =
  | { type: 'new'; kind: FileKind }
  | { type: 'prompt-file'; parent: string }
  | { type: 'prompt-folder'; parent: string }
  | { type: 'rename'; entry: Entry }
  | { type: 'delete'; entries: Entry[] }
  | { type: 'quick' }
  | { type: 'import' }
  | { type: 'scope'; focus?: string }
  | { type: 'blockbench' }
  | { type: 'skeletons' }
  | { type: 'file-skeleton'; rel: string }
  | { type: 'ignored' }
  | { type: 'undo-history' }
  | { type: 'external'; record: DragRecord; folder: string; conflicts: string[] }
  | { type: 'split' }
  | { type: 'fixes' }
  | { type: 'merge'; entry: Entry; target: string; folder: string; conflicts: string[]; cut: boolean }
  | { type: 'gamelog' }
  | { type: 'docs'; start?: string }
  | { type: 'settings' }
  | { type: 'search' }
  | { type: 'history'; rel: string }
  | { type: 'report'; result: ImportResult }
  | null;

const RECHECK_MS = 600;

/** How long after the last keystroke a file is checked as it is typed. */
const LIVE_CHECK_MS = 250;

const nameOf = (rel: string) => rel.slice(rel.lastIndexOf('/') + 1);
const parentOf = (rel: string) => (rel.includes('/') ? rel.slice(0, rel.lastIndexOf('/')) : '');

function readSide(): 'left' | 'right' {
  try {
    return localStorage.getItem('tree-side') === 'left' ? 'left' : 'right';
  } catch {
    return 'right';
  }
}

const DEFAULT_SIZES = { side: 290, problems: 210 };
const clampSide = (width: number) => Math.max(200, Math.min(700, Math.round(width)));
const clampProblems = (height: number) => Math.max(70, Math.min(Math.round(window.innerHeight * 0.7), Math.round(height)));

/** The sizes of the file tree and the problems panel, as the person last dragged them. */
function readSizes(): { side: number; problems: number } {
  try {
    const stored = JSON.parse(localStorage.getItem('ph.layout') ?? '{}') as { side?: number; problems?: number };

    return { side: clampSide(stored.side ?? DEFAULT_SIZES.side), problems: clampProblems(stored.problems ?? DEFAULT_SIZES.problems) };
  } catch {
    return { ...DEFAULT_SIZES };
  }
}

function saveSizes(sizes: { side: number; problems: number }): void {
  try {
    localStorage.setItem('ph.layout', JSON.stringify(sizes));
  } catch {
    /* Only not remembered. */
  }
}

function readView(): 'form' | 'json' {
  try {
    return localStorage.getItem('girl-view') === 'json' ? 'json' : 'form';
  } catch {
    return 'form';
  }
}

export function Workspace({ opened, onHome, startImport }: { opened: Opened; onHome: () => void; startImport?: boolean }) {
  const [tabs, setTabs] = useState<Tab[]>([]);
  const [active, setActive] = useState<string | null>(null);
  const tabStrip = useRef<HTMLDivElement>(null);

  /* With more tabs than fit, the one in use is brought into view (the strip only, not the page around it), and the wheel moves along the strip. */
  useEffect(() => {
    const strip = tabStrip.current;
    const tab = strip?.querySelector('.tab.active') as HTMLElement | null;

    if (!strip || !tab) return;

    if (tab.offsetLeft < strip.scrollLeft) strip.scrollLeft = tab.offsetLeft;
    else if (tab.offsetLeft + tab.offsetWidth > strip.scrollLeft + strip.clientWidth) strip.scrollLeft = tab.offsetLeft + tab.offsetWidth - strip.clientWidth;
  }, [active, tabs.length]);
  /* The problems of each file as it is (replaced as it is typed in), and the ones that come from the pack as a whole; shown together. */
  const [fileProblems, setFileProblems] = useState<Record<string, Diagnostic[]>>({});
  const [packProblems, setPackProblems] = useState<Record<string, Diagnostic[]>>({});
  const problems = useMemo(() => {
    const out: Record<string, Diagnostic[]> = {};

    for (const [rel, list] of Object.entries(fileProblems)) out[rel] = [...list];
    for (const [rel, list] of Object.entries(packProblems)) (out[rel] ??= []).push(...list);

    return out;
  }, [fileProblems, packProblems]);
  const recheckSeq = useRef(0);
  const editCounter = useRef(0);
  const lastEdit = useRef(new Map<string, number>());
  const [checking, setChecking] = useState(false);
  const [saveState, setSaveState] = useState<'saved' | 'saving' | 'idle'>('idle');
  const [version, setVersion] = useState(0);
  const [side, setSide] = useState<'left' | 'right'>(readSide);
  const [collapsed, setCollapsed] = useState(false);
  /* A tab being dragged along the tab bar, as in a Chromium browser: it follows the pointer sideways, the others slide out of its way, and it settles into its place when let go.
     `dx` is how far it is from where it started; `shifts` how far each other tab has slid; `settling` while it glides into its place. */
  const [tabDrag, setTabDrag] = useState<{ rel: string; dx: number; shifts: Record<string, number>; settling: boolean } | null>(null);
  const dragInfo = useRef<{ rel: string; from: number; order: string[]; rects: { left: number; width: number }[]; startX: number; startScroll: number; moving: boolean; slot: number; dx: number } | null>(null);
  /* A click comes after letting go of a drag: it must not be taken for a click on the tab. */
  const justDragged = useRef(false);
  const [selected, setSelected] = useState<Entry | null>(null);
  /* Everything selected in the file tree (Ctrl+click and Shift+click add to it); `selected` is the one clicked last. */
  const [selection, setSelection] = useState<Entry[]>([]);

  /** What the keys and the menu act on: the whole selection, or the one clicked when nothing else is. */
  const picked = (): Entry[] => (selection.length > 0 ? selection : selected ? [selected] : []);

  const selectMany = (entries: Entry[], focus: Entry | null) => {
    setSelection(entries);
    setSelected(focus);
  };

  const clearSelection = () => selectMany([], null);
  const [collapseKey, setCollapseKey] = useState(0);
  const [tabMenu, setTabMenu] = useState<{ x: number; y: number; rel: string } | null>(null);
  const [sizes, setSizes] = useState(readSizes);
  const startSizes = useRef(sizes);
  const sizesRef = useRef(sizes);

  sizesRef.current = sizes;
  /* Asks the file tree to turn a name into a text box (from the right click menu). */
  const [renameAsk, setRenameAsk] = useState<{ rel: string; n: number } | null>(null);
  /* Asks the file tree to show a file: its folders open and it is selected (Go to it in the Problems panel). */
  const [revealAsk, setRevealAsk] = useState<{ rel: string; n: number } | null>(null);
  const [dialog, setDialog] = useState<Dialog>(startImport ? { type: 'import' } : null);

  /* A pack in an older format is offered its update as soon as it opens. */
  useEffect(() => { if (opened.meta.mod_source) return; void api.migrationStatus().then(status => { if (status.needed) setDialog({ type: 'split' }); }).catch(() => undefined); }, []);
  const [menu, setMenu] = useState<{ x: number; y: number; entry: Entry | null } | null>(null);
  const [cursor, setCursor] = useState({ line: 1, column: 1 });
  const [view, setView] = useState<'form' | 'json'>(readView);
  const [reference, setReference] = useState<Reference | null>(null);
  const [packTraits, setPackTraits] = useState<string[]>([]);
  const [liveText, setLiveText] = useState('');

  const host = useRef<HTMLDivElement>(null);
  const editor = useRef<ReturnType<typeof ide.create> | null>(null);
  const tabsRef = useRef<Tab[]>([]);
  const problemsRef = useRef<Record<string, Diagnostic[]>>({});
  const saveTimers = useRef(new Map<string, number>());
  const listeners = useRef(new Map<string, { dispose(): void }>());
  const recheckTimer = useRef<number>();
  const pending = useRef<{ line: number; column: number } | null>(null);
  const stamps = useRef(new Map<string, string | null>());
  const knownFiles = useRef('');

  tabsRef.current = tabs;
  problemsRef.current = problems;

  /* ---------- Problems ---------- */

  const recheck = async () => {
    const mine = ++recheckSeq.current;
    const started = editCounter.current;

    setChecking(true);

    try {
      const result = await api.checkProject();

      /* A newer check was started while this one ran: its answer is the one to show. */
      if (mine !== recheckSeq.current) return;

      const group = (list: Diagnostic[]) => {
        const grouped: Record<string, Diagnostic[]> = {};

        for (const problem of list) (grouped[problem.file] ??= []).push(problem);

        return grouped;
      };

      setPackProblems(group(result.pack));

      /* A file typed in while the check ran keeps the answer for its newer text. */
      setFileProblems(previous => {
        const next = group(result.files);

        for (const [rel, edited] of lastEdit.current) if (edited > started) next[rel] = previous[rel] ?? [];

        return next;
      });
    } catch (error) {
      if (mine === recheckSeq.current) notify(messageOf(error));
    } finally {
      if (mine === recheckSeq.current) setChecking(false);
    }
  };

  const scheduleRecheck = () => {
    window.clearTimeout(recheckTimer.current);
    recheckTimer.current = window.setTimeout(() => void recheck(), RECHECK_MS);
  };

  /* The squiggles follow the problems of each open file. */
  useEffect(() => {
    for (const tab of tabs) if (tab.view === 'text') ide.showProblems(tab.rel, problems[tab.rel] ?? []);
  }, [problems, tabs.length]);

  /* ---------- Saving ---------- */

  const save = async (rel: string) => {
    window.clearTimeout(saveTimers.current.get(rel));
    saveTimers.current.delete(rel);

    const model = ide.monaco.editor.getModel(ide.uriOf(rel));

    if (!model) return;

    const text = model.getValue();

    setSaveState('saving');

    try {
      const written = await api.writeFile(rel, text);

      stamps.current.set(rel, written.stamp);
      setFileProblems(previous => ({ ...previous, [rel]: written.diagnostics }));
      setTabs(previous => previous.map(t => (t.rel === rel && model.getValue() === text ? { ...t, dirty: false } : t)));
      setSaveState('saved');
      scheduleRecheck();
    } catch (error) {
      setSaveState('idle');
      notify('Could not save ' + rel + ': ' + messageOf(error));
    }
  };

  /*
   * The problems of a file as it is typed, not only once it is saved: a short pause after the last keystroke, the text checked as it is, and the squiggles moved. The answer is
   * dropped if the text has moved on while it was coming back, so a slow answer never paints over a newer one.
   */
  const liveTimers = useRef(new Map<string, number>());

  const scheduleLiveCheck = (rel: string) => {
    lastEdit.current.set(rel, ++editCounter.current);
    window.clearTimeout(liveTimers.current.get(rel));
    liveTimers.current.set(rel, window.setTimeout(() => {
      const model = ide.monaco.editor.getModel(ide.uriOf(rel));

      if (!model) return;

      const text = model.getValue();

      void api.checkText(rel, text).then(found => {
        if (model.getValue() === text) setFileProblems(previous => ({ ...previous, [rel]: found }));
      }).catch(() => undefined);
    }, LIVE_CHECK_MS));
  };

  const scheduleSave = (rel: string) => {
    window.clearTimeout(saveTimers.current.get(rel));
    saveTimers.current.set(rel, window.setTimeout(() => void save(rel), getSettings().autosaveMs));
  };

  const saveAll = async () => {
    await Promise.all([...saveTimers.current.keys()].map(rel => save(rel)));
  };

  /* An update about to be installed asks for everything to be saved first. */
  useEffect(() => {
    const flush = () => void saveAll();

    window.addEventListener('pc-save-all', flush);
    return () => window.removeEventListener('pc-save-all', flush);
  }, []);

  /* ---------- Opening and closing ---------- */

  /* The scene simulator is a tab of its own for a scene file, named `simulate:<the scene file>`. */
  const located = (file: string): FileKind => (/\/girls\/[^/]+\.json$/.test(file) ? 'girl' : 'scene');

  /* A scene's layout opened in Blockbench: the scene whole when the toolkit can, else each role as a project. What could not be done is said (and logged by the Pack Creator). */
  const editSceneInBlockbench = async (sceneRel: string) => {
    try {
      await saveAll();

      const status = await api.blockbenchStatus();

      if (!status.exe || !status.versionOk) {
        setDialog({ type: 'blockbench' });
        return;
      }

      const done = await api.openSceneInBlockbench(sceneRel);

      notify(done.notes.length > 0 ? done.notes.join(' ') : 'The scene is open in Blockbench.', done.notes.length === 0);
    } catch (error) {
      notify('The scene could not be opened in Blockbench: ' + messageOf(error));
    }
  };

  /* Her model in the viewer, from her girl file: the nude one, or the dressed one if that is all she has. */
  const previewGirl = async (girlRel: string) => {
    const id = girlRel.split('/').pop()?.replace(/\.json$/, '') ?? '';

    try {
      const found = await api.viewerFiles(`data/x/asset_sync/strut/models/entities/girls/nude/${id}.strutmodel`);
      const model = found.models.find(m => m.includes('/nude/')) ?? found.models[0];

      if (model) void openFile(model);
      else notify(`${id} has no model in this pack yet.`);
    } catch (error) {
      notify(messageOf(error));
    }
  };

  const openSim = (sceneRel: string) => {
    const rel = 'simulate:' + sceneRel;

    if (!tabsRef.current.some(t => t.rel === rel)) setTabs(previous => [...previous, { rel, kind: located(sceneRel), view: 'sim', dirty: false }]);

    setActive(rel);
  };

  /* The pack's marketplace page is a tab of its own, `marketplace:`, kept with the project rather than in a file of the pack. */
  const MARKET = 'marketplace:';
  const [exporting, setExporting] = useState(false);

  const openMarket = () => {
    if (!tabsRef.current.some(t => t.rel === MARKET)) setTabs(previous => [...previous, { rel: MARKET, kind: 'pack_meta', view: 'market', dirty: false }]);

    setActive(MARKET);
  };

  const exportPhpack = async () => {
    await saveAll();
    setExporting(true);
  };

  /* Whether the editor takes the keyboard focus when a file opens. A single click on a file in the tree opens it but leaves the focus in the tree, so Ctrl+C still copies the file. */
  const keepFocus = useRef(false);

  const openFile = async (rel: string, at?: { line: number; column: number }, leaveFocus = false) => {
    pending.current = at ?? null;
    keepFocus.current = leaveFocus;

    if (!tabsRef.current.some(t => t.rel === rel)) {
      try {
        const located = await api.locateFile(rel);
        let tab: Tab;

        /* A model or an animation is shown in the viewer: it is read as a model, not as text. */
        const content = located.kind === 'model' || located.kind === 'animation' ? ({ type: 'viewer' } as const) : await api.readFile(rel);

        if (content.type === 'viewer') {
          tab = { rel, kind: located.kind, view: 'viewer', dirty: false };
        } else if (content.type === 'text') {
          const model = ide.modelFor(rel, content.text);

          listeners.current.get(rel)?.dispose();
          listeners.current.set(rel, model.onDidChangeContent(() => {
            setTabs(previous => previous.map(t => (t.rel === rel && !t.dirty ? { ...t, dirty: true } : t)));
            setSaveState('idle');
            scheduleSave(rel);
            scheduleLiveCheck(rel);
          }));
          void api.schemaFor(rel).then(schema => ide.setSchema(rel, schema)).catch(() => undefined);
          tab = { rel, kind: located.kind, view: 'text', dirty: false };
        } else if (content.type === 'binary' && rel.toLowerCase().endsWith('.png')) {
          tab = { rel, kind: located.kind, view: 'image', dirty: false, image: await api.readImage(rel), size: content.size };
        } else {
          tab = { rel, kind: located.kind, view: content.type === 'too_large' ? 'big' : 'binary', dirty: false, size: content.size };
        }

        stamps.current.set(rel, (await api.stamps([rel]))[0] ?? null);
        setTabs(previous => [...previous, tab]);
      } catch (error) {
        notify(messageOf(error));
        return;
      }
    }

    setActive(rel);
  };

  /** One place left or right (the tab menu and Ctrl+Shift+PageUp and PageDown). */
  const nudgeTab = (rel: string, step: -1 | 1) => {
    setTabs(previous => {
      const from = previous.findIndex(t => t.rel === rel);
      const to = from + step;

      if (from < 0 || to < 0 || to >= previous.length) return previous;

      const next = [...previous];

      [next[from], next[to]] = [next[to], next[from]];
      return next;
    });
  };

  /** The transform of a tab while one is being dragged: the dragged one follows the pointer, the others have slid aside. */
  const slideOf = (rel: string) => {
    if (!tabDrag) return undefined;

    return rel === tabDrag.rel
      ? { transform: `translateX(${tabDrag.dx}px)`, transition: tabDrag.settling ? 'transform 140ms ease' : 'none' }
      : { transform: `translateX(${tabDrag.shifts[rel] ?? 0}px)` };
  };

  const onTabDown = (event: PointerEvent, rel: string) => {
    const strip = tabStrip.current;

    if (event.button !== 0 || !strip || (event.target as Element | null)?.closest?.('.close') || tabDrag) return;

    /* As in a browser, the tab is the open one from the moment it is pressed. */
    setActive(rel);

    const elements = Array.from(strip.querySelectorAll<HTMLElement>('.tab'));
    const order = tabsRef.current.map(t => t.rel);

    dragInfo.current = { rel, from: order.indexOf(rel), order, rects: elements.map(e => ({ left: e.offsetLeft, width: e.offsetWidth })), startX: event.clientX, startScroll: strip.scrollLeft, moving: false, slot: order.indexOf(rel), dx: 0 };
    try {
      (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    } catch {
      /* The pointer is not one that can be captured; the drag still follows it over the bar. */
    }
  };

  const onTabMove = (event: PointerEvent) => {
    const info = dragInfo.current;
    const strip = tabStrip.current;

    if (!info || !strip || info.rects.length < 2 || info.from < 0) return;

    if (!info.moving) {
      if (Math.abs(event.clientX - info.startX) < 5) return;

      info.moving = true;
    }

    /* Near either end of the bar it scrolls, so a tab can be taken to one that is out of view. */
    const box = strip.getBoundingClientRect();

    if (event.clientX < box.left + 28) strip.scrollLeft -= 12;
    else if (event.clientX > box.right - 28) strip.scrollLeft += 12;

    const me = info.rects[info.from];
    const last = info.rects[info.rects.length - 1];
    /* It stays inside the bar: from the first tab's left edge to the last one's right edge. */
    const dx = Math.max(info.rects[0].left - me.left, Math.min(last.left + last.width - me.width - me.left, event.clientX - info.startX + (strip.scrollLeft - info.startScroll)));
    /* It has passed a tab when its edge on that side has gone over the tab's middle: its left edge for the tabs before it, its right edge for the tabs after it. (Its middle would not do: a tab wider than the first one could never get past it.) */
    const left = me.left + dx;
    const right = left + me.width;
    const slot = info.rects.filter((r, i) => i !== info.from && (i < info.from ? left >= r.left + r.width / 2 : right > r.left + r.width / 2)).length;
    const shifts: Record<string, number> = {};

    info.order.forEach((rel, i) => {
      if (i === info.from) return;

      const index = i < info.from ? i : i - 1;

      /* Those before its new place that were after it slide left; those from its new place on that were before it slide right, each by the width of the dragged tab. */
      shifts[rel] = index < slot ? (i > info.from ? -me.width : 0) : i < info.from ? me.width : 0;
    });

    info.slot = slot;
    info.dx = dx;
    setTabDrag({ rel: info.rel, dx, shifts, settling: false });
  };

  const onTabUp = (event: PointerEvent) => {
    const info = dragInfo.current;

    dragInfo.current = null;

    if (!info || !info.moving) return;

    try {
      (event.currentTarget as HTMLElement).releasePointerCapture(event.pointerId);
    } catch {
      /* Already let go. */
    }

    /* The click that follows is not a click on the tab. */
    justDragged.current = true;
    window.setTimeout(() => { justDragged.current = false; }, 0);

    /* It glides to the place it was taken to, then the order is changed and the slide is undone, so nothing jumps. */
    const me = info.rects[info.from];
    const target = info.slot <= info.from ? info.rects[info.slot].left : info.rects[info.slot].left + info.rects[info.slot].width - me.width;

    setTabDrag(previous => (previous ? { ...previous, dx: target - me.left, settling: true } : previous));

    window.setTimeout(() => {
      setTabs(previous => {
        const moving = previous.find(t => t.rel === info.rel);

        if (!moving) return previous;

        const rest = previous.filter(t => t.rel !== info.rel);

        return [...rest.slice(0, info.slot), moving, ...rest.slice(info.slot)];
      });
      setTabDrag(null);
    }, 150);
  };

  const closeTab = async (rel: string, discard = false) => {
    if (!discard && saveTimers.current.has(rel)) await save(rel);

    window.clearTimeout(saveTimers.current.get(rel));
    saveTimers.current.delete(rel);
    listeners.current.get(rel)?.dispose();
    listeners.current.delete(rel);
    ide.dropModel(rel);
    ide.forgetSchema(rel);

    const index = tabsRef.current.findIndex(t => t.rel === rel);
    const remaining = tabsRef.current.filter(t => t.rel !== rel);

    setTabs(remaining);
    setActive(current => (current === rel ? remaining[Math.min(index, remaining.length - 1)]?.rel ?? null : current));
  };

  /** Closes every tab at or under `rel` (a file that was renamed or deleted). */
  const closeUnder = async (rel: string, discard: boolean) => {
    for (const tab of tabsRef.current) if (tab.rel === rel || tab.rel.startsWith(rel + '/')) await closeTab(tab.rel, discard);
  };

  /* ---------- The editor ---------- */

  useEffect(() => {
    const instance = ide.create(host.current!);

    editor.current = instance;

    /* The editor follows the settings, now and when they change. */
    const applySettings = () => {
      const s = getSettings();

      instance.updateOptions({ fontSize: s.fontSize, minimap: { enabled: s.minimap }, wordWrap: s.wordWrap ? 'on' : 'off', tabSize: s.tabSize });
    };

    applySettings();

    const stopListening = onSettings(applySettings);

    instance.onDidChangeCursorPosition(event => setCursor({ line: event.position.lineNumber, column: event.position.column }));
    void recheck();

    return () => {
      stopListening();
      for (const timer of saveTimers.current.values()) window.clearTimeout(timer);
      instance.dispose();
      editor.current = null;
    };
  }, []);

  useEffect(() => {
    const instance = editor.current;
    const tab = tabs.find(t => t.rel === active);

    if (!instance) return;

    if (tab?.view === 'text') {
      const model = ide.monaco.editor.getModel(ide.uriOf(tab.rel));

      if (model) instance.setModel(model);

      if (pending.current) {
        const position = { lineNumber: pending.current.line, column: pending.current.column };

        instance.revealPositionInCenter(position);
        instance.setPosition(position);
        pending.current = null;
      }

      if (!keepFocus.current) instance.focus();

      keepFocus.current = false;
    } else {
      instance.setModel(null);
    }
  }, [active, tabs.length]);

  /* ---------- The guided form ---------- */

  useEffect(() => {
    void api.reference().then(setReference).catch(error => notify(messageOf(error)));
  }, []);

  useEffect(() => {
    void api.listFiles().then(files => setPackTraits(files.map(f => /\/girl_traits\/([^/]+)\.json$/.exec(f)?.[1]).filter((n): n is string => !!n)));
  }, [version]);

  const activeTab = tabs.find(t => t.rel === active);
  const FORM_KINDS: FileKind[] = ['girl', 'scene', 'strut_scene', 'trait', 'dialogue', 'social', 'armour_wearer', 'skeleton', 'part'];
  const formShown = activeTab?.view === 'text' && FORM_KINDS.includes(activeTab.kind) && view === 'form';

  /* The form shows the file's text as it is now, and follows every change to it. */
  useEffect(() => {
    if (!active || activeTab?.view !== 'text') return;

    const model = ide.monaco.editor.getModel(ide.uriOf(active));

    if (!model) return;

    setLiveText(model.getValue());

    const watch = model.onDidChangeContent(() => setLiveText(model.getValue()));

    return () => watch.dispose();
  }, [active, tabs.length]);

  /** The form wrote the file: the whole text is replaced as one edit, so undo still works. */
  const writeFromForm = (text: string) => {
    const model = active ? ide.monaco.editor.getModel(ide.uriOf(active)) : null;

    model?.pushEditOperations([], [{ range: model.getFullModelRange(), text }], () => null);
  };

  const chooseView = (next: 'form' | 'json') => {
    setView(next);

    try {
      localStorage.setItem('girl-view', next);
    } catch {
      /* Only not remembered. */
    }
  };

  /* ---------- Changes made by other programs ---------- */

  /* Every two seconds the open files and the list of files are looked at. A file that changed on disk is read again if there is nothing unsaved in it; if there is, the
     person is told, and the next save wins. A new, renamed or deleted file shows in the tree. */
  useEffect(() => {
    let running = false;

    const look = async () => {
      if (running || document.hidden) return;

      running = true;

      try {
        const open = tabsRef.current.filter(t => t.view === 'text');
        const now = await api.stamps(open.map(t => t.rel));

        for (let i = 0; i < open.length; i++) {
          const rel = open[i].rel;
          const before = stamps.current.get(rel);

          if (now[i] === before) continue;

          stamps.current.set(rel, now[i]);

          if (now[i] === null) {
            notify(`${rel} was deleted outside the Pack Creator. It stays open here; saving it makes it again.`);
            continue;
          }

          if (saveTimers.current.has(rel) || open[i].dirty) {
            notify(`${rel} was changed outside the Pack Creator while you have unsaved edits. Saving will replace the other change.`);
            continue;
          }

          const content = await api.readFile(rel);
          const model = ide.monaco.editor.getModel(ide.uriOf(rel));

          if (content.type === 'text' && model && model.getValue() !== content.text) {
            model.pushEditOperations([], [{ range: model.getFullModelRange(), text: content.text }], () => null);
            window.clearTimeout(saveTimers.current.get(rel));
            saveTimers.current.delete(rel);
            setTabs(previous => previous.map(t => (t.rel === rel ? { ...t, dirty: false } : t)));
            scheduleRecheck();
          }
        }

        const listing = (await api.listFiles()).join('\n');

        if (knownFiles.current !== '' && listing !== knownFiles.current) changed();

        knownFiles.current = listing;
      } catch {
        /* A failed look is tried again at the next one. */
      } finally {
        running = false;
      }
    };

    const timer = window.setInterval(() => void look(), 2000);

    return () => window.clearInterval(timer);
  }, []);

  /* ---------- Keys ---------- */

  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      /* F2 renames and Delete deletes what is selected in the tree, unless the person is typing somewhere. */
      const typing = (event.target as Element | null)?.closest?.('input, textarea, select, .monaco-editor') !== null && (event.target as Element | null)?.closest?.('input, textarea, select, .monaco-editor') !== undefined;

      /* The keys belong to the pane that has the focus: what is done to the file tree (copy, cut, paste, rename, delete, undo a move) is done only while the tree has the focus, and in
         the editor, the Problems list or a dialog the same keys are theirs. */
      const inTree = !!(event.target as Element | null)?.closest?.('.tree');

      if (inTree && !(event.ctrlKey || event.metaKey) && selected) {
        if (event.key === 'Delete') { event.preventDefault(); setDialog({ type: 'delete', entries: picked() }); return; }
      }

      if (event.key === 'F1') { event.preventDefault(); setDialog({ type: 'docs' }); return; }

      /* The shortcuts of the right click menu, as in Visual Studio Code, and Alt+Enter as in IntelliJ IDEA: the repairs of the selected file or folder (in the editor, Alt+Enter shows the
         fixes of the problem under the cursor). Ctrl+Alt+Enter outside the editor repairs the whole pack. */
      if (!typing) {
        const target = (inTree ? selected?.rel : active) ?? null;

        if (event.altKey && event.shiftKey && !event.ctrlKey && event.code === 'KeyC' && target) { event.preventDefault(); copyPath(target); return; }
        if (event.altKey && event.shiftKey && !event.ctrlKey && event.code === 'KeyR' && target && !target.startsWith('simulate:')) { event.preventDefault(); reveal(target); return; }
        if (event.altKey && !event.ctrlKey && !event.shiftKey && event.key === 'Enter') { event.preventDefault(); void fixAll(inTree && selected ? picked().map(e => e.rel) : active && !active.startsWith('simulate:') ? active : ''); return; }
        if (event.altKey && event.ctrlKey && !event.shiftKey && event.key === 'Enter') { event.preventDefault(); void fixAll(null); return; }
      }

      if (!(event.ctrlKey || event.metaKey)) return;

      const key = event.key.toLowerCase();

      /* Ctrl+C and Ctrl+X take the selected file or folder, and Ctrl+V puts it in the selected folder; a paste of files from Explorer is handled by the paste event. Left alone
         when the person has text selected, which is theirs to copy. */
      if (inTree && selected && (key === 'c' || key === 'x') && !event.shiftKey) {
        event.preventDefault();
        takeEntries(picked(), key === 'x');
        return;
      }

      /* Ctrl+D duplicates what is selected in the tree (the same as the menu's Duplicate). */
      if (inTree && key === 'd' && !event.shiftKey && !event.altKey && picked().length > 0) {
        event.preventDefault();
        void duplicateEntries(picked());
        return;
      }

      /* Ctrl+Shift+F searches every file; Ctrl+Tab goes to the next tab and Ctrl+Shift+Tab to the one before. */
      if (key === 'j') { event.preventDefault(); setDockOpen(open => !open); return; }
      if (key === 'f' && event.shiftKey) { event.preventDefault(); setDialog({ type: 'search' }); return; }

      /* Ctrl+Shift+PageUp and PageDown move the open tab one place left or right. */
      if (event.shiftKey && !event.altKey && (event.key === 'PageUp' || event.key === 'PageDown') && active) {
        event.preventDefault();
        nudgeTab(active, event.key === 'PageUp' ? -1 : 1);
        return;
      }

      if (event.key === 'Tab' && tabsRef.current.length > 1) {
        event.preventDefault();

        const at = tabsRef.current.findIndex(t => t.rel === active);
        const next = (at + (event.shiftKey ? -1 : 1) + tabsRef.current.length) % tabsRef.current.length;

        setActive(tabsRef.current[next].rel);
        return;
      }

      if (key === 'p') { event.preventDefault(); setDialog({ type: 'quick' }); }
      else if (key === 's') { event.preventDefault(); void saveAll(); }
      else if (key === 'w' && active) { event.preventDefault(); void closeTab(active); }
      else if (key === 'n') { event.preventDefault(); setDialog({ type: 'new', kind: 'girl' }); }
    };

    window.addEventListener('keydown', handler);
    return () => window.removeEventListener('keydown', handler);
  }, [active, selected, selection]);

  /* Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z are the project's, wherever the focus is (the editor's own undo is not used, so there is one history and it does what it says). They are taken
     before the editor sees them. Only a text box of a form or a dialog keeps its own, which is about what is typed in it. */
  const stepRef = useRef<(how: 'undo' | 'redo') => Promise<void>>(async () => undefined);

  useEffect(() => {
    const onUndoKeys = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey) return;

      const key = event.key.toLowerCase();

      if (key !== 'z' && key !== 'y') return;
      if ((event.target as Element | null)?.closest?.('input, textarea, select, [contenteditable="true"]') && !(event.target as Element).closest('.monaco-editor')) return;
      if (document.querySelector('.dialog')) return;

      event.preventDefault();
      event.stopPropagation();
      void stepRef.current(key === 'y' || event.shiftKey ? 'redo' : 'undo');
    };

    window.addEventListener('keydown', onUndoKeys, true);
    return () => window.removeEventListener('keydown', onUndoKeys, true);
  }, []);

  /* Ctrl+V: files copied in Explorer (or another program) are copied into the pack, and otherwise what Ctrl+C or Ctrl+X took in the tree is pasted. Not while typing, where a
     paste is text. */
  useEffect(() => {
    const onPaste = (event: ClipboardEvent) => {
      if ((event.target as Element | null)?.closest?.('input, textarea, select, .monaco-editor')) return;

      /* A paste into the file tree is for the tree; anywhere else a paste of what the tree took is not made (it is not what was pointed at). Files from Explorer are still taken in. */
      const inTree = !!(event.target as Element | null)?.closest?.('.tree');

      /* What Ctrl+C put on the Windows clipboard comes back as a file too: when it is the one thing the tree took, it is pasted as that (a copy or a move inside the pack) and not
         imported again as if it came from outside. */
      const taken = treeClipboard.current;
      const ownFile = !!taken && event.clipboardData !== null && event.clipboardData.files.length === taken.entries.length && Array.from(event.clipboardData.files).every(f => taken.entries.some(e => e.name === f.name));

      if (event.clipboardData && hasFiles(event.clipboardData) && !ownFile) {
        event.preventDefault();
        void importFromOutside(event.clipboardData, targetFolder());
      } else if (treeClipboard.current && inTree) {
        event.preventDefault();
        void pasteInTree();
      }
    };

    window.addEventListener('paste', onPaste);
    return () => window.removeEventListener('paste', onPaste);
  }, [selected, selection]);

  /* A right click menu goes away when anything outside it is pressed (in the capture phase, so a part of the page that swallows its clicks, like the editor, cannot keep it up), on Escape, and when the window loses focus. */
  useEffect(() => {
    const closeAll = () => { setMenu(null); setTabMenu(null); };
    const outside = (event: Event) => { if (!(event.target instanceof Element) || !event.target.closest('.menu')) closeAll(); };
    const escape = (event: KeyboardEvent) => { if (event.key === 'Escape') closeAll(); };

    window.addEventListener('click', closeAll);
    window.addEventListener('mousedown', outside, true);
    window.addEventListener('contextmenu', outside, true);
    window.addEventListener('keydown', escape);
    window.addEventListener('blur', closeAll);

    return () => {
      window.removeEventListener('click', closeAll);
      window.removeEventListener('mousedown', outside, true);
      window.removeEventListener('contextmenu', outside, true);
      window.removeEventListener('keydown', escape);
      window.removeEventListener('blur', closeAll);
    };
  }, []);

  /* ---------- Tree actions ---------- */

  const changed = () => {
    setVersion(v => v + 1);
    scheduleRecheck();
  };

  /* After a repair the list is not left waiting for the delay that typing gets: the repaired problems go from it at once and the pack is checked straight away. */
  const changedNow = (repaired?: (problem: Diagnostic) => boolean) => {
    if (repaired) {
      const without = (all: Record<string, Diagnostic[]>) => Object.fromEntries(Object.entries(all).map(([file, list]) => [file, list.filter(p => !repaired(p))]));

      setFileProblems(without);
      setPackProblems(without);
    }

    setVersion(v => v + 1);
    window.clearTimeout(recheckTimer.current);
    void recheck();
  };

  const parentFolder = (entry: Entry | null) => (entry ? (entry.is_dir ? entry.rel : parentOf(entry.rel)) : '');

  /*
   * The undo history of the project: one list of everything done to its files (typing, moves, renames, deletes, repairs, imports), kept by the Pack Creator itself and not by the
   * editor, so Ctrl+Z takes back the last thing that was done wherever the focus is, and Ctrl+Y does it again. What the history changed on disk is read again into the open files.
   */
  const [epoch, setEpoch] = useState(0);
  const undoing = useRef(false);

  const afterHistory = async (done: JournalApplied) => {
    for (const rel of done.rels) {
      const tab = tabsRef.current.find(t => t.rel === rel);

      if (!tab) continue;

      window.clearTimeout(saveTimers.current.get(rel));
      saveTimers.current.delete(rel);

      if (tab.view === 'text') {
        try {
          const content = await api.readFile(rel);
          const model = ide.monaco.editor.getModel(ide.uriOf(rel));

          if (content.type === 'text' && model && model.getValue() !== content.text) model.pushEditOperations([], [{ range: model.getFullModelRange(), text: content.text }], () => null);

          window.clearTimeout(saveTimers.current.get(rel));
          saveTimers.current.delete(rel);
          stamps.current.set(rel, (await api.stamps([rel]))[0]);
          setTabs(previous => previous.map(t => (t.rel === rel ? { ...t, dirty: false } : t)));
        } catch {
          await closeTab(rel, true);
        }
      }
    }

    /* A file the history took away is closed; the viewers of files it changed show them again. */
    const now = await api.stamps(tabsRef.current.filter(t => t.view !== 'sim' && t.view !== 'market').map(t => t.rel)).catch(() => []);

    tabsRef.current.filter(t => t.view !== 'sim' && t.view !== 'market').forEach((t, i) => { if (now[i] === null) void closeTab(t.rel, true); });
    setEpoch(e => e + 1);
    clearSelection();
    changedNow();
  };

  const stepHistory = async (how: 'undo' | 'redo') => {
    if (undoing.current) return;

    undoing.current = true;

    try {
      /* What was typed a moment ago is written first, so it is a step of the history and not lost. */
      await saveAll();

      const done = await (how === 'undo' ? api.journalUndo() : api.journalRedo());

      if (!done) { notify(how === 'undo' ? 'Nothing to undo.' : 'Nothing to redo.', true); return; }

      await afterHistory(done);
      notify(`${how === 'undo' ? 'Undid' : 'Redid'}: ${done.label}. (${how === 'undo' ? 'Ctrl+Y does it again' : 'Ctrl+Z takes it back'}.)`, true);
    } catch (error) {
      notify(messageOf(error));
    } finally {
      undoing.current = false;
    }
  };

  const jumpHistory = async (cursor: number) => {
    try {
      await saveAll();

      const done = await api.journalGoto(cursor);

      if (done) {
        await afterHistory(done);
        notify(`The project is at step ${done.cursor} of ${done.total} of its history.`, true);
      }
    } catch (error) {
      notify(messageOf(error));
    }
  };

  stepRef.current = stepHistory;

  /* ---------- Files from outside, and copy / cut / paste ---------- */

  /** What Ctrl+C or Ctrl+X took in the tree: pasting copies it (or moves it, for a cut) into the selected folder. */
  const treeClipboard = useRef<{ entries: Entry[]; cut: boolean } | null>(null);

  /* Where a paste or an undropped import goes: the selected folder, or the folder of the selected file, or the top of the pack. */
  const targetFolder = () => (selected ? (selected.is_dir ? selected.rel : parentOf(selected.rel)) : '');

  /** Files dragged in from another program (or pasted) are copied into a folder of the pack. The transfer is read at once, because it is gone when the handler returns. */
  const importFromOutside = async (transfer: DataTransfer, folder: string) => {
    const reading = collect(transfer);

    try {
      const { files, skipped } = await reading;

      if (files.length === 0) {
        notify(skipped.length > 0 ? `Nothing was added: ${skipped.join(', ')} could not be read or is too big (200 MB is the most for one file).` : 'There was nothing to add.');
        return;
      }

      const made = await api.importFiles(folder, files);

      changed();
      notify(
        made.length === 1 ? `Added ${made[0]}.` : `Added ${made.length} items to ${folder || 'the top of the pack'}.` + (skipped.length > 0 ? ` Left out: ${skipped.join(', ')}.` : ''),
        skipped.length === 0,
      );
    } catch (error) {
      notify(messageOf(error));
    }
  };

  /** Pastes what Ctrl+C or Ctrl+X took in the tree. */
  const pasteInTree = async () => {
    const taken = treeClipboard.current;

    if (!taken) return;

    const folder = targetFolder();

    try {
      if (taken.cut) {
        for (const entry of taken.entries) await moveEntry(entry, folder);

        treeClipboard.current = null;
      } else {
        const copies: string[] = [];

        for (const entry of taken.entries) copies.push(await api.copyInto(entry.rel, folder));

        changed();
        notify(copies.length === 1 ? `Copied to ${copies[0]}.` : `Copied ${copies.length} items to ${folder || 'the top of the pack'}.`, true);
      }
    } catch (error) {
      notify(messageOf(error));
    }
  };

  const doRename = async (entry: Entry, name: string) => {
    const target = (parentOf(entry.rel) ? parentOf(entry.rel) + '/' : '') + name;

    setDialog(null);

    try {
      await closeUnder(entry.rel, false);
      await api.renameEntry(entry.rel, target);
      changed();
    } catch (error) {
      notify(messageOf(error));
    }
  };

  /*
   * Moves an entry to `target`. A folder moved onto one of the same name is merged into it, as in Windows: what is inside goes inside, folder by folder. When files with the same name
   * are in the way, the person is asked: replace them, or leave them and keep the ones being moved where they are.
   */
  const moveEntry = async (entry: Entry, folder: string, replace?: boolean) => {
    const target = (folder ? folder + '/' : '') + entry.name;

    if (target === entry.rel) return;

    try {
      if (replace === undefined) {
        const conflicts = await api.moveConflicts(entry.rel, target);

        if (conflicts.length > 0) {
          setDialog({ type: 'merge', entry, target, folder, conflicts, cut: false });
          return;
        }
      }

      await closeUnder(entry.rel, false);

      const done = await api.mergeMoveEntry(entry.rel, target, replace ?? false);

      clearSelection();
      changed();
      notify(
        done.merged
          ? `${entry.name} was merged into ${folder || 'the top of the pack'}: ${done.moved} moved, ${done.replaced} replaced, ${done.skipped} left as they were.`
          : `${entry.name} was moved to ${folder || 'the top of the pack'}. (Ctrl+Z undoes it.)`,
        true
      );
    } catch (error) {
      notify(messageOf(error));
    }
  };

  /*
   * An entry of another window's pack was dropped on a folder: it is copied in (the other pack keeps it), merging with a folder of the same name. When files with the same name
   * are in the way, the person is asked: replace them, or leave the ones that are there.
   */
  const copyFromOtherWindow = async (record: DragRecord, folder: string, replace?: boolean) => {
    const name = record.rel.slice(record.rel.lastIndexOf('/') + 1);

    try {
      if (replace === undefined) {
        const conflicts = await api.dragCopyConflicts(record, folder);

        if (conflicts.length > 0) {
          setDialog({ type: 'external', record, folder, conflicts });
          return;
        }
      }

      const done = await api.dragCopy(record, folder, replace ?? false);

      changed();
      notify(`${name} was copied from the other window to ${folder || 'the top of the pack'}: ${done.copied} new${done.replaced > 0 ? `, ${done.replaced} replaced` : ''}${done.skipped > 0 ? `, ${done.skipped} left as they were` : ''}.`, true);
    } catch (error) {
      notify(messageOf(error));
    }
  };

  /* An entry was dragged onto a folder (or the top of the pack): it moves there, keeping its name. */
  const doMove = async (entries: Entry[], folder: string) => {
    for (const entry of entries) await moveEntry(entry, folder);
  };

  const doDelete = async (entries: Entry[]) => {
    setDialog(null);

    try {
      for (const entry of entries) {
        await closeUnder(entry.rel, true);
        await api.deleteEntry(entry.rel);
      }

      clearSelection();
      changed();
      notify(entries.length === 1 ? `${entries[0].name} was moved to the Recycle Bin.` : `${entries.length} items were moved to the Recycle Bin.`, true);
    } catch (error) {
      changed();
      notify(messageOf(error));
    }
  };

  const doCreate = async (parent: string, name: string, isDir: boolean) => {
    const rel = (parent ? parent + '/' : '') + name;

    setDialog(null);

    try {
      await api.createEntry(rel, isDir);
      changed();

      if (!isDir) await openFile(rel);
    } catch (error) {
      notify(messageOf(error));
    }
  };

  /* ---------- Getting the pack out ---------- */

  const errorCount = () => Object.values(problemsRef.current).flat().filter(p => p.severity === 'error').length;

  const exportZip = async () => {
    await saveAll();

    const destination = await pickSavePath('Save the pack as a zip', opened.meta.name + '.zip');

    if (!destination) return;

    try {
      const count = await api.exportZip(destination);

      notify(`Saved ${count} files to ${destination}.` + (errorCount() > 0 ? ` The pack still has ${errorCount()} errors.` : ''), errorCount() === 0);
    } catch (error) {
      notify(messageOf(error));
    }
  };

  const tryInWorld = async () => {
    await saveAll();

    const world = await pickFolder("Choose the world's folder (the one with level.dat)", (await api.savesDir()) ?? undefined);

    if (!world) return;

    try {
      const target = await api.installPack(world);

      notify(`Copied to ${target}. In the game, run /reload (or open the world), then check the pack is listed with /datapack list.` + (errorCount() > 0 ? ` The pack still has ${errorCount()} errors.` : ''), errorCount() === 0);
    } catch (error) {
      notify(messageOf(error));
    }
  };

  /* The tour opens by itself the first time a project is opened, and after that only when asked for. Skipping it also silences the one on the home page. */
  const [touring, setTouring] = useState(false);
  const [dockOpen, setDockOpen] = useState(false);
  const [dockPrefs, setDockPrefs] = useState<DockPrefs>(loadPrefs);

  useEffect(() => {
    if (tourSeen('workspace')) return;

    const timer = window.setTimeout(() => setTouring(true), 700);

    return () => window.clearTimeout(timer);
  }, []);

  const endTour = (skipped: boolean) => {
    markTours(...(skipped ? ALL_TOURS : (['workspace'] as const)));
    setTouring(false);
  };

  const jump = (problem: Diagnostic) => {
    void openFile(problem.file, { line: problem.line, column: problem.column });
    setRevealAsk(previous => ({ rel: problem.file, n: (previous?.n ?? 0) + 1 }));
  };

  /* Applies the repair of a problem from the list: the file is opened and the problem's range replaced, as the lightbulb in the editor would. */
  const applyFix = async (problem: Diagnostic) => {
    if (!problem.fix) return;

    await openFile(problem.file, { line: problem.line, column: problem.column });

    const model = ide.monaco.editor.getModel(ide.uriOf(problem.file));

    if (!model) return;

    model.pushEditOperations([], [{ range: new ide.monaco.Range(problem.line, problem.column, problem.end_line, problem.end_column), text: problem.fix.replacement }], () => null);
  };

  /* A repair that is not a change of text (a skeleton id written into a model): made on the file, then everything is checked again. */
  const applyAction = async (problem: Diagnostic) => {
    if (!problem.action) return;

    try {
      await saveAll();
      const said = await api.applyProblemAction(problem.file, problem.action.id);

      changedNow(p => p.file === problem.file && p.code === problem.code);
      notify(said, true);
    } catch (error) {
      notify(messageOf(error));
    }
  };

  /* Every certain repair of the pack, or of one file: unsaved edits are saved first, and the open files are read again as they change on disk. */
  const fixAll = async (target: string | string[] | null) => {
    const files = target === null ? [null] : Array.isArray(target) ? target : [target];

    try {
      await saveAll();

      const done = { text_fixes: 0, actions: 0, files: 0, failed: [] as string[] };

      for (const file of files) {
        const one = await api.fixAllProblems(file);

        done.text_fixes += one.text_fixes;
        done.actions += one.actions;
        done.files += one.files;
        done.failed.push(...one.failed);
      }

      const parts = [done.text_fixes > 0 ? `${done.text_fixes} change${done.text_fixes === 1 ? '' : 's'} in the text` : '', done.actions > 0 ? `${done.actions} file repair${done.actions === 1 ? '' : 's'}` : ''].filter(Boolean);

      if (done.failed.length > 0) notify(`Fixed ${parts.join(' and ') || 'nothing'}, but ${done.failed.length} could not be: ${done.failed[0]}`);
      else notify(parts.length > 0 ? `Fixed ${parts.join(' and ')} in ${done.files} file${done.files === 1 ? '' : 's'}.` : 'Nothing could be fixed by itself: what is left needs a decision.', parts.length > 0);

      changedNow(p => files.some(file => file === null || file === '' || p.file === file || p.file.startsWith(file + '/')) && (!!p.action?.bulk || !!p.fix?.safe));
    } catch (error) {
      notify(messageOf(error));
    }
  };

  /* Sets a problem aside: just it, its kind in its file, or its kind everywhere. It leaves the list at once, and is kept ignored (Ignored... lists them). */
  const ignoreProblem = async (problem: Diagnostic, how: 'one' | 'file' | 'kind') => {
    try {
      await api.ignoreAdd(problem.code, how === 'kind' ? null : problem.file, how === 'one' ? problem.message : null);
      changedNow(p => p.code === problem.code && (how === 'kind' || p.file === problem.file) && (how !== 'one' || p.message === problem.message));
      notify(how === 'one' ? 'That problem is ignored.' : how === 'file' ? `${problem.code} is ignored in ${nameOf(problem.file)}.` : `${problem.code} is ignored in this project.`, true);
    } catch (error) {
      notify(messageOf(error));
    }
  };

  /* The editor's lightbulb (Alt+Enter) can ignore a problem too. */
  const ignoreRef = useRef(ignoreProblem);

  ignoreRef.current = ignoreProblem;

  useEffect(() => {
    ide.onIgnore((rel, code, message, how) => void ignoreRef.current({ file: rel, code, message } as Diagnostic, how));

    return () => ide.onIgnore(null);
  }, []);

  const setSideAndRemember = () => {
    const next = side === 'right' ? 'left' : 'right';

    setSide(next);

    try {
      localStorage.setItem('tree-side', next);
    } catch {
      /* The choice is only not remembered. */
    }
  };

  /* ---------- Right click menus ---------- */

  /** What "fix all" would repair at or under a path of the pack. */
  const certainCount = (rel: string) => Object.entries(problemsRef.current).reduce((total, [file, list]) => (file === rel || file.startsWith(rel + '/') ? total + list.filter(p => !!p.action?.bulk || !!p.fix?.safe).length : total), 0);

  /* Ctrl+X and Ctrl+C: the entry is taken, so Ctrl+V puts it in the selected folder; on the Windows clipboard as well, so it can be pasted into Explorer. */
  const takeEntries = (entries: Entry[], cut: boolean) => {
    if (entries.length === 0) return;

    treeClipboard.current = { entries, cut };
    void api.copyToClipboard(entries.map(e => e.rel), cut).catch(error => notify(messageOf(error)));
    notify(`${entries.length === 1 ? entries[0].name : `${entries.length} items`} ${cut ? 'cut' : 'copied'}. Select a folder and press Ctrl+V, or paste ${entries.length === 1 ? 'it' : 'them'} into Explorer.`, true);
  };

  /* Copies each entry beside itself (`name_copy.json`), as the menu's Duplicate and Ctrl+D do. */
  const duplicateEntries = async (entries: Entry[]) => {
    try {
      for (const e of entries) await api.duplicateEntry(e.rel);

      changed();
      notify(entries.length === 1 ? `Copied ${entries[0].name}.` : `Copied ${entries.length} items.`, true);
    } catch (error) {
      notify(messageOf(error));
    }
  };

  const copyPath = (rel: string) => void navigator.clipboard.writeText(rel).then(() => notify('Path copied.', true));
  const reveal = (rel: string) => void api.revealInExplorer(rel).catch(error => notify(messageOf(error)));

  const KINDS: { kind: FileKind; label: string }[] = [
    { kind: 'girl', label: 'Girl' }, { kind: 'scene', label: 'Scene' }, { kind: 'trait', label: 'Instinct' }, { kind: 'personality', label: 'Personality' }, { kind: 'dialogue', label: 'Dialogue' }, { kind: 'social', label: 'Small talk' },
  ];

  /* The menu of the file tree, laid out like Visual Studio Code's: what is made, what is done to this file, cut and paste, paths, and what changes it. */
  const treeMenuItems = (entry: Entry | null): MenuItem[] => {
    const folder = parentFolder(entry);
    const items: MenuItem[] = [
      { label: 'New File…', run: () => setDialog({ type: 'prompt-file', parent: folder }) },
      { label: 'New Folder…', run: () => setDialog({ type: 'prompt-folder', parent: folder }) },
      { label: 'New', items: KINDS.map(({ kind, label }) => ({ label: `${label}…`, run: () => setDialog({ type: 'new', kind }) })) },
    ];

    if (!entry) {
      items.push('sep', { label: 'Paste', key: 'Ctrl+V', disabled: !treeClipboard.current, run: () => void pasteInTree() });
      return items;
    }

    /* A right click on something that is part of a selection is a menu for all of it; one thing at a time has the rest. */
    const group = picked().some(e => e.rel === entry.rel) ? picked() : [entry];
    const many = group.length > 1;
    const own: MenuItem[] = [];
    const fixable = group.reduce((total, e) => total + certainCount(e.rel), 0);

    if (!many && !entry.is_dir) own.push({ label: 'Open', run: () => void openFile(entry.rel) });
    if (!many && /^data\/[^/]+\/scenes\/[^/]+\.json$/.test(entry.rel)) own.push({ label: 'Who this scene is for…', run: () => setDialog({ type: 'scope', focus: entry.name.replace(/\.json$/, '') }) });
    if (!many && /\.(strutmodel|strutanim)$/.test(entry.rel)) own.push({ label: 'Skeleton id…', run: () => setDialog({ type: 'file-skeleton', rel: entry.rel }) });
    if (fixable > 0) own.push({ label: `Fix Problems Here (${fixable})`, key: 'Alt+Enter', run: () => void fixAll(group.map(e => e.rel)) });
    if (own.length > 0) items.push('sep', ...own);

    items.push(
      'sep',
      { label: 'Cut', key: 'Ctrl+X', run: () => takeEntries(group, true) },
      { label: 'Copy', key: 'Ctrl+C', run: () => takeEntries(group, false) },
      { label: 'Paste', key: 'Ctrl+V', disabled: !treeClipboard.current, run: () => void pasteInTree() },
      'sep',
      { label: many ? `Copy Paths (${group.length})` : 'Copy Path', key: 'Shift+Alt+C', run: () => (many ? void navigator.clipboard.writeText(group.map(e => e.rel).join('\n')).then(() => notify('Paths copied.', true)) : copyPath(entry.rel)) },
      { label: 'Show in File Explorer', key: 'Shift+Alt+R', disabled: many, run: () => reveal(entry.rel) },
      'sep',
      { label: 'Rename…', key: 'F2', disabled: many, run: () => setRenameAsk(previous => ({ rel: entry.rel, n: (previous?.n ?? 0) + 1 })) },
      { label: many ? `Duplicate (${group.length})` : 'Duplicate', key: 'Ctrl+D', run: () => void duplicateEntries(group) },
      { label: many ? `Delete (${group.length})` : 'Delete', key: 'Delete', run: () => setDialog({ type: 'delete', entries: group }) },
    );

    return items;
  };

  const tabMenuItems = (rel: string): MenuItem[] => {
    const items: MenuItem[] = [
      { label: 'Close', key: 'Ctrl+W', run: () => void closeTab(rel) },
      { label: 'Close Others', run: () => { for (const t of tabsRef.current) if (t.rel !== rel) void closeTab(t.rel); } },
      { label: 'Close All', run: () => { for (const t of tabsRef.current) void closeTab(t.rel); } },
      'sep',
      { label: 'Move Left', key: 'Ctrl+Shift+PageUp', disabled: tabsRef.current[0]?.rel === rel, run: () => nudgeTab(rel, -1) },
      { label: 'Move Right', key: 'Ctrl+Shift+PageDown', disabled: tabsRef.current[tabsRef.current.length - 1]?.rel === rel, run: () => nudgeTab(rel, 1) },
    ];

    if (!rel.startsWith('simulate:')) items.push('sep', { label: 'Copy Path', key: 'Shift+Alt+C', run: () => copyPath(rel) }, { label: 'Show in File Explorer', key: 'Shift+Alt+R', run: () => reveal(rel) });

    return items;
  };

  /* ---------- View ---------- */

  const all = useMemo(() => Object.values(problems).flat(), [problems]);
  const errors = all.filter(p => p.severity === 'error').length;
  const warnings = all.filter(p => p.severity === 'warning').length;
  const tab = tabs.find(t => t.rel === active);
  const showEditor = tab?.view === 'text';

  const dockItems: DockItem[] = [
    { id: 'play', icon: 'play', label: 'Try in a world', desc: 'Copy the pack into a world to test it in the game', group: 'Pack', tour: 'play', run: () => void tryInWorld() },
    { id: 'export', icon: 'export', label: 'Export as zip', desc: 'Write the pack as a zip to share', group: 'Pack', tour: 'export', run: () => void exportZip() },
    { id: 'undo-history', icon: 'undo', label: 'Undo history', desc: 'Everything done to the project, in order: go back to any step (Ctrl+Z, Ctrl+Y)', group: 'Pack', run: () => setDialog({ type: 'undo-history' }) },
    { id: 'update', icon: 'split', label: 'Update the pack', desc: 'One model per participant, in place (can be undone)', group: 'Pack', tour: 'update', run: () => setDialog({ type: 'split' }) },
    { id: 'fixes', icon: 'wrench', label: 'Fix the models', desc: 'Armour, arms and the old male rig: apply all or pick', group: 'Pack', tour: 'fixes', run: () => setDialog({ type: 'fixes' }) },
    { id: 'import', icon: 'import', label: 'Import an old girl', desc: 'From her resource pack (folder or zip) or profile', group: 'Girls and scenes', tour: 'import', run: () => setDialog({ type: 'import' }) },
    { id: 'scope', icon: 'scope', label: 'Who each scene is for', desc: 'One girl, or every girl on a skeleton', group: 'Girls and scenes', tour: 'scope', run: () => setDialog({ type: 'scope' }) },
    { id: 'file-rig', icon: 'rig', label: 'Skeleton id of this file', desc: 'Change the id of the open model or animation file (and her other files with it)', group: 'Girls and scenes', run: () => (active && /\.(strutmodel|strutanim)$/.test(active) ? setDialog({ type: 'file-skeleton', rel: active }) : notify('Open a model or an animation file first.', true)) },
    { id: 'rig', icon: 'rig', label: 'Skeleton ids', desc: 'Which rig each model and animation file is made for', group: 'Girls and scenes', tour: 'rig', run: () => setDialog({ type: 'skeletons' }) },
    { id: 'blockbench', icon: 'cube', label: 'Blockbench', desc: 'Install it, or open it with the Strut Toolkit', group: 'Models and Blockbench', tour: 'blockbench', run: () => setDialog({ type: 'blockbench' }) },
    { id: 'log', icon: 'log', label: 'Game log', desc: 'What the game said about this pack on its last run', group: 'Help', tour: 'log', run: () => setDialog({ type: 'gamelog' }) },
    { id: 'docs', icon: 'docs', label: 'Documentation', desc: 'How girls, scenes, traits, dialogue and assets work (F1)', group: 'Help', tour: 'docs', run: () => setDialog({ type: 'docs' }) },
    { id: 'tour', icon: 'help', label: 'Take the tour', desc: 'A short walk round this window', group: 'Help', tour: 'tour', run: () => setTouring(true) },
    { id: 'market', icon: 'export', label: 'Marketplace page', desc: "The pack's page on the marketplace: words, pictures, the packs it needs", group: 'Pack', run: openMarket },
    { id: 'phpack', icon: 'export', label: 'Export .phpack', desc: 'Check the pack and its page, and save one file to send to Mandy', group: 'Pack', run: () => void exportPhpack() }
  ];
  const pinnedItems = arrange(dockItems, dockPrefs).filter(item => dockPrefs.pinned.includes(item.id));

  return (
    <div class="workspace">
      <div class="topbar">
        <IconButton left icon="home" tip="Back to the projects" onClick={() => void (async () => { await saveAll(); onHome(); })()} />
        <span class="name">{opened.meta.name}</span>
        <span class="chip" title="The namespace of this pack's data">{opened.meta.namespace}</span>
        {opened.meta.mod_source && <span class="chip mod-chip" title={`The mod itself: every file here is a file of ${opened.meta.mod_source}. data/<namespace>/asset_sync is the mod's assets/<namespace>.`}>mod</span>}
        <span class="grow" />
        <IconButton primary tour="new" icon="plus" tip="New girl, scene, trait, dialogue... (Ctrl+N)" onClick={() => setDialog({ type: 'new', kind: 'girl' })} />
        <IconButton tour="quick" icon="search" tip="Open a file by name (Ctrl+P)" onClick={() => setDialog({ type: 'quick' })} />
        <IconButton tour="find" icon="find" tip="Find and replace in all files (Ctrl+Shift+F)" onClick={() => setDialog({ type: 'search' })} />
        <button class="btn small primary" title="Check the pack and its marketplace page, and save it as one file to send to Mandy" onClick={() => void exportPhpack()}>Export .phpack</button>
        <span class="bar-sep" />
        <span class="bar-sep" />
        {pinnedItems.map(item => <IconButton key={item.id} icon={item.icon} tip={`${item.label}: ${item.desc}`} onClick={item.run} />)}
        {pinnedItems.length > 0 && <span class="bar-sep" />}
        <IconButton tour="dock" icon="dots" tip="Tools: every tool with its name (Ctrl+J). Customize it there" onClick={() => setDockOpen(open => !open)} />
        <IconButton tour="settings" icon="settings" tip="Settings" onClick={() => setDialog({ type: 'settings' })} />
        <IconButton icon={side === 'left' ? 'sideLeft' : 'sideRight'} tip={`File tree: on the ${side}. Click to move it to the ${side === 'left' ? 'right' : 'left'}`} onClick={setSideAndRemember} />
      </div>

      <div class={'body tree-' + side}>
        <aside class="sidebar" style={{ width: sizes.side }}>
          <div class="sidebar-head">
            <span>Files</span>
            <span class="spacer" />
            <button class="icon-btn" data-tip="Fold all folders" aria-label="Fold all folders" onClick={() => setCollapseKey(n => n + 1)}><ToolIcon name="collapse" /></button>
            <button class="btn ghost small" title={selected ? `New file in ${parentFolder(selected) || 'the pack'}` : 'New file'} onClick={() => setDialog({ type: 'prompt-file', parent: parentFolder(selected) })}>＋ File</button>
            <button class="btn ghost small" title={selected ? `New folder in ${parentFolder(selected) || 'the pack'}` : 'New folder'} onClick={() => setDialog({ type: 'prompt-folder', parent: parentFolder(selected) })}>＋ Folder</button>
          </div>
          <button class={'market-entry' + (active === MARKET ? ' on' : '')} title="The pack's page on the marketplace: its words and pictures" onClick={openMarket}><FileIcon kind="pack_meta" /><span>Marketplace page</span></button>
          <Tree version={version} collapseKey={collapseKey} active={active} selected={selected?.rel ?? null} selection={selection.map(e => e.rel)} problems={problems} onOpen={(rel, focusEditor) => void openFile(rel, undefined, !focusEditor)} onSelectMany={selectMany} onMove={(entries, folder) => void doMove(entries, folder)} onDropFiles={(transfer, folder) => void importFromOutside(transfer, folder)} onDropForeign={(record, folder) => void copyFromOtherWindow(record, folder)} onRename={(entry, name) => void doRename(entry, name)} renameAsk={renameAsk} revealAsk={revealAsk} onContext={(entry, x, y) => { setMenu({ entry, x, y }); }} />
        </aside>

        <Splitter
          direction="vertical"
          onStart={() => { startSizes.current = sizes; }}
          onDrag={dx => setSizes(s => ({ ...s, side: clampSide(startSizes.current.side + (side === 'right' ? -dx : dx)) }))}
          onEnd={() => saveSizes(sizesRef.current)}
          onReset={() => { const next = { ...sizes, side: DEFAULT_SIZES.side }; setSizes(next); saveSizes(next); }}
        />
        <main class="center">
          <div class="tabs" ref={tabStrip} onWheel={event => { const strip = tabStrip.current; if (strip && strip.scrollWidth > strip.clientWidth && Math.abs(event.deltaY) > Math.abs(event.deltaX)) { strip.scrollLeft += event.deltaY; event.preventDefault(); } }}>
            {tabs.map(t => (
              <div
                key={t.rel}
                class={'tab' + (t.rel === active ? ' active' : '') + (tabDrag?.rel === t.rel ? ' dragging' : '') + (tabDrag && tabDrag.rel !== t.rel ? ' sliding' : '')}
                title={t.rel}
                style={slideOf(t.rel)}
                onPointerDown={event => onTabDown(event, t.rel)}
                onPointerMove={onTabMove}
                onPointerUp={onTabUp}
                onPointerCancel={onTabUp}
                onContextMenu={event => { event.preventDefault(); event.stopPropagation(); setTabMenu({ x: event.clientX, y: event.clientY, rel: t.rel }); }} onClick={() => { if (!justDragged.current) setActive(t.rel); }} onAuxClick={event => { if (event.button === 1) void closeTab(t.rel); }}>
                <FileIcon kind={t.kind} />
                <span>{t.view === 'sim' ? '▶ ' + nameOf(t.rel.slice(9)) : t.view === 'market' ? 'Marketplace page' : nameOf(t.rel)}</span>
                {t.dirty ? <span class="dot" title="Saving soon" /> : null}
                <button class="close" title="Close (Ctrl+W)" onClick={event => { event.stopPropagation(); void closeTab(t.rel); }}>×</button>
              </div>
            ))}
          </div>

          {tab?.view === 'text' && (
            <div class="viewbar">
              {FORM_KINDS.includes(tab.kind) && (
                <>
                  <button class={'seg' + (view === 'form' ? ' on' : '')} onClick={() => chooseView('form')}>Form</button>
                  <button class={'seg' + (view === 'json' ? ' on' : '')} onClick={() => chooseView('json')}>JSON</button>
                </>
              )}
              <span class="grow" />
              <button class="btn ghost small" title="Tidy the file's layout (Shift+Alt+F)" onClick={() => void editor.current?.getAction('editor.action.formatDocument')?.run()}>Format</button>
              {tab.kind === 'strut_scene' && <button class="btn small" title="Open this scene in Blockbench: the host and the male with their clips" onClick={() => void editSceneInBlockbench(tab.rel)}>Edit in Blockbench</button>}
              {tab.kind === 'girl' && <button class="btn small" title="See her model in the viewer, with her animations" onClick={() => void previewGirl(tab.rel)}>▶ Preview</button>}
              {(tab.kind === 'scene' || tab.kind === 'strut_scene') && <button class="btn small" title="Play this scene as the game does: strip, bed, join, thrust, cues" onClick={() => openSim(tab.rel)}>▶ Simulate</button>}
              <button class="btn ghost small" title="Earlier versions of this file" onClick={() => setDialog({ type: 'history', rel: tab.rel })}>History…</button>
            </div>
          )}

          <div class="editor-area">
            <div class="editor-host" ref={host} style={{ visibility: showEditor && !formShown ? 'visible' : 'hidden' }} />

            {formShown && reference && activeTab?.kind === 'girl' && (
              <GirlForm text={liveText} reference={reference} packTraits={packTraits} onChange={writeFromForm} onShowJson={() => chooseView('json')} />
            )}
            {formShown && activeTab?.kind === 'armour_wearer' && (
              <WearerForm rel={activeTab.rel} text={liveText} onChange={writeFromForm} onShowJson={() => chooseView('json')} />
            )}
            {formShown && reference && activeTab?.kind === 'trait' && (
              <TraitForm text={liveText} reference={reference} onChange={writeFromForm} onShowJson={() => chooseView('json')} />
            )}
            {formShown && reference && activeTab?.kind === 'dialogue' && (
              <DialogueForm text={liveText} reference={reference} onChange={writeFromForm} onShowJson={() => chooseView('json')} />
            )}
            {formShown && reference && activeTab?.kind === 'social' && (
              <SocialForm text={liveText} reference={reference} onChange={writeFromForm} onShowJson={() => chooseView('json')} />
            )}
            {formShown && reference && activeTab?.kind === 'scene' && (
              <SceneForm text={liveText} reference={reference} onChange={writeFromForm} onShowJson={() => chooseView('json')} />
            )}
            {formShown && activeTab?.kind === 'skeleton' && (
              <SkeletonForm rel={activeTab.rel} text={liveText} onChange={writeFromForm} onShowJson={() => chooseView('json')} />
            )}
            {formShown && reference && activeTab?.kind === 'part' && (
              <PartForm rel={activeTab.rel} text={liveText} reference={reference} onChange={writeFromForm} onShowJson={() => chooseView('json')} />
            )}
            {formShown && reference && activeTab?.kind === 'strut_scene' && (
              <LayoutSettingsForm text={liveText} reference={reference} onChange={writeFromForm} onShowJson={() => chooseView('json')} />
            )}

            {!tab && (
              <div class="overlay">
                <div class="welcome">
                  <h2>{opened.meta.name}</h2>
                  <div>Open a file from the tree, or press <kbd>Ctrl</kbd> + <kbd>P</kbd> to find one.</div>
                  <div><kbd>Ctrl</kbd> + <kbd>N</kbd> makes a new girl, scene, trait or dialogue.</div>
                  <div>Everything is saved as you type.</div>
                </div>
              </div>
            )}
            {tab?.view === 'viewer' && <Viewer key={tab.rel + ':' + epoch} rel={tab.rel} />}
            {tab?.view === 'sim' && <SimView key={tab.rel} sceneRel={tab.kind === 'scene' || tab.kind === 'strut_scene' ? tab.rel.slice(9) : ''} girlRel={tab.kind === 'girl' ? tab.rel.slice(9) : ''} />}
            {tab?.view === 'market' && <MarketPage key={MARKET} onExport={() => void exportPhpack()} />}
            {exporting && <ExportDialog onClose={() => setExporting(false)} onShowPage={openMarket} />}
            {tab?.view === 'image' && tab.image && <ImageView key={tab.rel} src={tab.image} rel={tab.rel} size={tab.size} />}
            {(tab?.view === 'binary' || tab?.view === 'big') && (
              <div class="overlay">
                <div class="welcome">
                  <h2>{nameOf(tab.rel)}</h2>
                  <div>{tab.view === 'big' ? 'This file is too large to open here.' : 'This is not a text file, so it cannot be edited here.'}</div>
                  <div class="muted">{Math.round((tab.size ?? 0) / 1024)} KiB</div>
                </div>
              </div>
            )}
          </div>

          {!collapsed && (
            <Splitter
              direction="horizontal"
              onStart={() => { startSizes.current = sizes; }}
              onDrag={(_, dy) => setSizes(s => ({ ...s, problems: clampProblems(startSizes.current.problems - dy) }))}
              onEnd={() => saveSizes(sizesRef.current)}
              onReset={() => { const next = { ...sizes, problems: DEFAULT_SIZES.problems }; setSizes(next); saveSizes(next); }}
            />
          )}
          <Problems height={sizes.problems} problems={all} activeFile={active ?? null} checking={checking} collapsed={collapsed} onToggle={() => setCollapsed(c => !c)} onJump={jump} onFix={problem => void applyFix(problem)} onAction={problem => void applyAction(problem)} onFixAll={file => void fixAll(file)} onIgnore={(problem, how) => void ignoreProblem(problem, how)} onShowIgnored={() => setDialog({ type: 'ignored' })} onReveal={file => setRevealAsk(previous => ({ rel: file, n: (previous?.n ?? 0) + 1 }))} onRecheck={() => void recheck()} />
        </main>
      </div>

      <div class="statusbar">
        <span class={saveState === 'saved' ? 'saved' : saveState === 'saving' ? 'saving' : ''}>{saveState === 'saved' ? 'All changes saved' : saveState === 'saving' ? 'Saving…' : tabs.some(t => t.dirty) ? 'Unsaved changes' : 'Autosave is on'}</span>
        <span>{errors} errors · {warnings} warnings</span>
        <span class="right">
          {showEditor && <span>Ln {cursor.line}, Col {cursor.column}</span>}
          <span>{opened.root}</span>
        </span>
      </div>

      {tabMenu && <ContextMenu x={tabMenu.x} y={tabMenu.y} items={tabMenuItems(tabMenu.rel)} onClose={() => setTabMenu(null)} />}
      {menu && <ContextMenu x={menu.x} y={menu.y} items={treeMenuItems(menu.entry)} onClose={() => setMenu(null)} />}

      {dialog?.type === 'new' && (
        <NewFileDialog initialKind={dialog.kind} onClose={() => setDialog(null)} onCreated={rel => { setDialog(null); changed(); void openFile(rel); }} />
      )}
      {dialog?.type === 'prompt-file' && <Prompt title="New file" label={`In ${dialog.parent || 'the pack'}`} confirm="Create" onClose={() => setDialog(null)} onDone={name => void doCreate(dialog.parent, name, false)} />}
      {dialog?.type === 'prompt-folder' && <Prompt title="New folder" label={`In ${dialog.parent || 'the pack'}`} confirm="Create" onClose={() => setDialog(null)} onDone={name => void doCreate(dialog.parent, name, true)} />}
      {dialog?.type === 'rename' && <Prompt title="Rename" label="New name" initial={dialog.entry.name} confirm="Rename" onClose={() => setDialog(null)} onDone={name => void doRename(dialog.entry, name)} />}
      {dialog?.type === 'delete' && <Confirm title="Delete" text={dialog.entries.length === 1 ? `Move ${dialog.entries[0].name} to the Recycle Bin?` : `Move these ${dialog.entries.length} items to the Recycle Bin?\n${dialog.entries.slice(0, 8).map(e => e.name).join(', ')}${dialog.entries.length > 8 ? ', ...' : ''}`} confirm="Delete" onClose={() => setDialog(null)} onDone={() => void doDelete(dialog.entries)} />}
      {dialog?.type === 'scope' && <ScopeDialog focus={dialog.focus} onClose={() => setDialog(null)} onChanged={changed} />}
      {dialog?.type === 'import' && <ImportDialog onClose={() => setDialog(null)} onImported={result => { changed(); setDialog({ type: 'report', result }); }} />}
      {dialog?.type === 'history' && <HistoryDialog rel={dialog.rel} current={liveText} onRestore={text => { setDialog(null); writeFromForm(text); }} onClose={() => setDialog(null)} />}
      {dialog?.type === 'search' && <SearchDialog onClose={() => setDialog(null)} onOpen={(rel, at) => void openFile(rel, at)} onReplaced={changed} />}
      {dialog?.type === 'settings' && <SettingsDialog onClose={() => setDialog(null)} onResetLayout={() => { const next = { ...DEFAULT_SIZES }; setSizes(next); saveSizes(next); }} />}
      {dialog?.type === 'docs' && <DocsDialog start={dialog.start} onClose={() => setDialog(null)} onTour={() => { setDialog(null); setTouring(true); }} />}
      <Dock open={dockOpen || touring} items={dockItems} prefs={dockPrefs} onPrefs={setDockPrefs} onClose={() => setDockOpen(false)} />
      {touring && <Tour steps={workspaceSteps(page => { endTour(false); setDialog({ type: 'docs', start: page }); })} onDone={() => endTour(false)} onSkip={() => endTour(true)} />}
      {dialog?.type === 'gamelog' && <GameLogDialog onClose={() => setDialog(null)} onOpen={rel => void openFile(rel)} />}
      {dialog?.type === 'merge' && (
        <Modal title="Merge folders" onClose={() => setDialog(null)}>
          <p style="margin-top:0"><b>{dialog.folder || 'The top of the pack'}</b> already has a {dialog.entry.is_dir ? 'folder' : 'file'} called <b>{dialog.entry.name}</b>. {dialog.entry.is_dir ? 'What is inside it goes inside the one there.' : ''}</p>
          <p>{dialog.conflicts.length} file{dialog.conflicts.length === 1 ? ' has' : 's have'} the same name as one already there:</p>
          <div class="muted" style="max-height:180px;overflow:auto">{dialog.conflicts.slice(0, 50).map(c => <div key={c}>{c}</div>)}{dialog.conflicts.length > 50 && <div>and {dialog.conflicts.length - 50} more</div>}</div>
          <div class="foot">
            <button class="btn ghost" onClick={() => setDialog(null)}>Cancel</button>
            <button class="btn" onClick={() => { const d = dialog; setDialog(null); void moveEntry(d.entry, d.folder, false); }}>Skip those files</button>
            <button class="btn primary" onClick={() => { const d = dialog; setDialog(null); void moveEntry(d.entry, d.folder, true); }}>Replace them</button>
          </div>
        </Modal>
      )}
      {dialog?.type === 'fixes' && <FixesDialog onClose={() => setDialog(null)} />}
      {dialog?.type === 'split' && <SplitDialog onClose={() => setDialog(null)} />}
      {dialog?.type === 'skeletons' && <SkeletonDialog onClose={() => setDialog(null)} />}
      {dialog?.type === 'ignored' && <IgnoredDialog onClose={() => setDialog(null)} onChanged={() => changedNow()} />}
      {dialog?.type === 'undo-history' && <UndoHistoryDialog onClose={() => setDialog(null)} onJump={jumpHistory} />}
      {dialog?.type === 'file-skeleton' && <FileSkeletonDialog rel={dialog.rel} onClose={() => setDialog(null)} onDone={() => changedNow()} />}
      {dialog?.type === 'external' && (
        <Modal title="Copy from the other window" onClose={() => setDialog(null)}>
          <p style="margin-top:0">{dialog.conflicts.length} file{dialog.conflicts.length === 1 ? ' has' : 's have'} the same name as one already in <b>{dialog.folder || 'the top of the pack'}</b>:</p>
          <div class="muted" style="max-height:180px;overflow:auto">{dialog.conflicts.slice(0, 50).map(c => <div key={c}>{c}</div>)}{dialog.conflicts.length > 50 && <div>and {dialog.conflicts.length - 50} more</div>}</div>
          <div class="foot">
            <button class="btn ghost" onClick={() => setDialog(null)}>Cancel</button>
            <button class="btn" onClick={() => { const d = dialog; setDialog(null); void copyFromOtherWindow(d.record, d.folder, false); }}>Keep the ones here</button>
            <button class="btn primary" onClick={() => { const d = dialog; setDialog(null); void copyFromOtherWindow(d.record, d.folder, true); }}>Replace them</button>
          </div>
        </Modal>
      )}
      {dialog?.type === 'blockbench' && <BlockbenchDialog onClose={() => setDialog(null)} />}
      {dialog?.type === 'report' && <ImportReport result={dialog.result} onClose={() => setDialog(null)} onOpen={() => { const rel = dialog.result.girl; setDialog(null); void openFile(rel); }} />}
      {dialog?.type === 'quick' && <QuickOpen onClose={() => setDialog(null)} onOpen={rel => { setDialog(null); void openFile(rel); }} />}
    </div>
  );
}
