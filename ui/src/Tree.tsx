import { useEffect, useMemo, useRef, useState } from 'preact/hooks';
import { api } from './api';
import { Chevron, FileIcon, FolderIcon } from './icons';
import { messageOf, notify } from './notify';
import { hasFiles } from './dropped';
import type { Diagnostic, DragRecord, Entry } from './types';

interface Props {
  /** Changes whenever files were made, renamed or deleted, so open folders are read again. */
  version: number;
  active: string | null;
  /** What was last clicked in the tree, a file or a folder: new files and folders are made under it. */
  selected: string | null;
  /** Everything that is selected (Ctrl+click adds or takes one away, Shift+click takes a run of rows); `selected` is the last one clicked. */
  selection: string[];
  /** Changes when the person asks to fold every folder. */
  collapseKey?: number;
  problems: Record<string, Diagnostic[]>;
  /** A file was opened from the tree. `focusEditor` is false for a single click, which leaves the keys with the tree (so Ctrl+C still copies the file), and true for Enter or a double click. */
  onOpen: (rel: string, focusEditor: boolean) => void;
  /** The selection changed: what is selected now, and the one the keys and new files go by. */
  onSelectMany: (entries: Entry[], focus: Entry | null) => void;
  /** Entries were dropped on a folder ('' is the top of the pack). */
  onMove: (entries: Entry[], folder: string) => void;
  /** Files were dropped from another program onto a folder ('' is the top of the pack). The transfer has to be read straight away, in this call. */
  onDropFiles: (transfer: DataTransfer, folder: string) => void;
  /** An entry of another Pack Creator window's pack was dropped on a folder ('' is the top of the pack): it is copied in. */
  onDropForeign: (record: DragRecord, folder: string) => void;
  onContext: (entry: Entry | null, x: number, y: number) => void;
  /** An entry was renamed in the tree (the name is the new one, not a path). */
  onRename: (entry: Entry, name: string) => void;
  /** Asks the tree to start renaming an entry (from the menu); the number changes with each ask. */
  renameAsk?: { rel: string; n: number } | null;
  /** Asks the tree to show an entry: its folders are opened down to it, it is selected and scrolled into view (from Go to it in the Problems panel). */
  revealAsk?: { rel: string; n: number } | null;
}

/** How many errors and warnings each file and each folder holds, worked out once for every file with problems (not once for every row). */
function tally(problems: Record<string, Diagnostic[]>): Map<string, { error: number; warning: number }> {
  const totals = new Map<string, { error: number; warning: number }>();

  for (const [file, list] of Object.entries(problems)) {
    let error = 0;
    let warning = 0;

    for (const d of list) {
      if (d.severity === 'error') error++;
      else if (d.severity === 'warning') warning++;
    }

    if (error === 0 && warning === 0) continue;

    /* The file itself and every folder above it. */
    for (let at = file.length; at > 0; at = file.lastIndexOf('/', at - 1)) {
      const key = file.slice(0, at);
      const entry = totals.get(key) ?? { error: 0, warning: 0 };

      entry.error += error;
      entry.warning += warning;
      totals.set(key, entry);

      if (at === -1) break;
    }
  }

  return totals;
}

/** The bytes of a file, ready as an address the browser can fetch, so that dragging the file out of the window (onto the desktop, a folder, another program) makes a copy of it there. */
const outgoing = new Map<string, string>();

/** The most a file may be to be offered for dragging out, in bytes: it is read whole before the drag, and has to be ready when the drag begins. */
const DRAG_OUT_LIMIT = 25 * 1024 * 1024;

const MIME: Record<string, string> = { json: 'application/json', png: 'image/png', jpg: 'image/jpeg', ogg: 'audio/ogg', mcmeta: 'application/json', txt: 'text/plain' };

/** Reads a file at the moment the pointer goes down on it, which is a moment before a drag can start. */
async function prepareDragOut(entry: Entry) {
  if (entry.is_dir || entry.size > DRAG_OUT_LIMIT || outgoing.has(entry.rel)) return;

  try {
    const base64 = await api.readAsset(entry.rel);
    const bytes = Uint8Array.from(atob(base64), c => c.charCodeAt(0));
    const extension = entry.name.includes('.') ? entry.name.slice(entry.name.lastIndexOf('.') + 1).toLowerCase() : '';

    outgoing.set(entry.rel, URL.createObjectURL(new Blob([bytes], { type: MIME[extension] ?? 'application/octet-stream' })));
    window.setTimeout(() => { const url = outgoing.get(entry.rel); if (url) URL.revokeObjectURL(url); outgoing.delete(entry.rel); }, 60000);
  } catch {
    /* It is only not offered for dragging out. */
  }
}

/* The entry being dragged. A drag carries only text, and the page knows which entry it was. */
let dragged: Entry | null = null;
/* Everything that goes with it: the whole selection when the one picked up is part of it. */
let draggedAll: Entry[] = [];

/* What another window of the Pack Creator is dragging over this one: asked of the program when a drag with text comes in (the drag carries only the entry's path, and the program
   knows which pack it is in), and forgotten when the drag leaves or is dropped. */
let foreign: DragRecord | null = null;
let asking = false;

function lookForeign(transfer: DataTransfer | null | undefined) {
  if (dragged || foreign || asking || !transfer || !Array.from(transfer.types).includes('text/plain')) return;

  asking = true;
  void api.dragPeek().then(record => { foreign = record; }).catch(() => { foreign = null; }).finally(() => { asking = false; });
}

/** Whether what is over the tree is an entry of another window's pack (and not text from somewhere else). */
const fromOtherWindow = () => !dragged && foreign !== null;

/** Which of the dragged entries can go into `folder` (the others are already there, or are a folder being put into itself). */
const droppable = (entries: Entry[], folder: string) => entries.filter(entry => canDrop(entry, folder));

/** Whether `entry` may be dropped into `folder`: not where it already is, and a folder not into itself or something inside itself. */
function canDrop(entry: Entry | null, folder: string): boolean {
  if (!entry) return false;

  const parent = entry.rel.includes('/') ? entry.rel.slice(0, entry.rel.lastIndexOf('/')) : '';

  if (parent === folder) return false;

  return !(entry.is_dir && (folder === entry.rel || folder.startsWith(entry.rel + '/')));
}

export function Tree({ version, active, selected, selection, collapseKey, problems, onOpen, onSelectMany, onMove, onDropFiles, onDropForeign, onContext, onRename, renameAsk, revealAsk }: Props) {
  const [dropOn, setDropOn] = useState<string | null>(null);
  /* The entry whose name is being typed in its row, as in Windows Explorer. */
  const [editing, setEditing] = useState<string | null>(null);
  /* A click on what was already selected waits for the double click time; if no second click comes, the name becomes a text box (click, wait, click, as in Explorer). */
  const slowClick = useRef<number>();
  const treeWasFocused = useRef(false);
  /* Where a run of rows selected with Shift starts: the row last clicked without Shift. */
  const anchor = useRef<string | null>(null);

  const stopSlowClick = () => window.clearTimeout(slowClick.current);

  useEffect(() => {
    if (renameAsk) setEditing(renameAsk.rel);
  }, [renameAsk?.n]);

  /* Show a file: every folder above it is read and opened, then the file is selected and scrolled to. */
  useEffect(() => {
    if (!revealAsk) return;

    void (async () => {
      const parts = revealAsk.rel.split('/');
      const open: string[] = [];
      let listing: Entry[] = children[''] ?? (await load(''));

      for (let i = 1; i < parts.length; i++) {
        const folder = parts.slice(0, i).join('/');

        open.push(folder);
        listing = await load(folder);
      }

      setExpanded(previous => new Set([...previous, '', ...open]));

      const entry = listing.find(e => e.rel === revealAsk.rel);

      if (entry) {
        anchor.current = entry.rel;
        onSelectMany([entry], entry);
      }

      /* Once the rows are drawn. */
      window.setTimeout(() => (document.querySelector(`.tree-row[data-rel="${CSS.escape(revealAsk.rel)}"]`) as HTMLElement | null)?.scrollIntoView({ block: 'nearest' }), 60);
    })();
  }, [revealAsk?.n]);
  const [children, setChildren] = useState<Record<string, Entry[]>>({});
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const totals = useMemo(() => tally(problems), [problems]);

  const load = async (rel: string, quiet = false): Promise<Entry[]> => {
    try {
      const entries = await api.listDir(rel);

      setChildren(previous => ({ ...previous, [rel]: entries }));
      return entries;
    } catch (error) {
      /* A folder that was open and is not there any more (it was renamed or moved, here or by another program) just closes: it is not an error. */
      if (quiet) {
        setExpanded(previous => { const next = new Set(previous); next.delete(rel); return next; });
        setChildren(previous => { const next = { ...previous }; delete next[rel]; return next; });
      } else {
        notify(messageOf(error));
      }

      return [];
    }
  };

  /* The first time, the top of the pack is opened down to the namespace, which is where the work is. */
  useEffect(() => {
    void (async () => {
      const open = new Set<string>(['']);
      const top = await load('');

      if (top.some(e => e.rel === 'data')) {
        open.add('data');

        for (const ns of await load('data')) {
          if (ns.is_dir) {
            open.add(ns.rel);
            await load(ns.rel);
          }
        }
      }

      setExpanded(open);
    })();
  }, []);

  /* Fold every folder, leaving the top of the pack open. */
  useEffect(() => {
    if (collapseKey) setExpanded(new Set(['']));
  }, [collapseKey]);

  /* After a change, every open folder is read again. */
  useEffect(() => {
    if (version === 0) return;

    for (const rel of expanded) void load(rel, true);
  }, [version]);

  const toggle = async (entry: Entry) => {
    const next = new Set(expanded);

    if (next.has(entry.rel)) {
      next.delete(entry.rel);
    } else {
      next.add(entry.rel);
      await load(entry.rel);
    }

    setExpanded(next);
  };

  /* The rows in view, from the top: what the arrow keys move through. */
  const visible = (): Entry[] => {
    const out: Entry[] = [];
    const add = (list: Entry[]) => { for (const entry of list) { out.push(entry); if (entry.is_dir && expanded.has(entry.rel)) add(children[entry.rel] ?? []); } };

    add(children[''] ?? []);
    return out;
  };

  /* The keys of a tree, while it has the focus: Up and Down move the selection, Right opens a folder (or goes into it) and Left closes it (or goes to the one it is in), Enter opens a
     file in the editor or opens and closes a folder. Everything else (Ctrl+C, F2, Delete...) is the workspace's, and acts on what is selected here. */
  const onKeys = (event: KeyboardEvent) => {
    if (event.target instanceof HTMLInputElement) return;

    /* Ctrl+A selects every row in view. */
    if ((event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === 'a') {
      event.preventDefault();
      event.stopPropagation();

      const all = visible();

      onSelectMany(all, all.find(e => e.rel === selected) ?? all[0] ?? null);
      return;
    }

    if (event.ctrlKey || event.altKey || event.metaKey) return;

    if (event.key === 'F2' && selected) {
      event.preventDefault();
      event.stopPropagation();
      setEditing(selected);
      return;
    }

    const rows = visible();
    const at = rows.findIndex(e => e.rel === selected);
    const current = at >= 0 ? rows[at] : null;

    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();

      const next = rows[Math.max(0, Math.min(rows.length - 1, at < 0 ? 0 : at + (event.key === 'ArrowDown' ? 1 : -1)))];

      if (!next) return;

      /* With Shift the run from where it began to the new row is selected; without, just the new row. */
      if (event.shiftKey) {
        const from = rows.findIndex(e => e.rel === (anchor.current ?? selected));
        const to = rows.indexOf(next);

        onSelectMany(from < 0 ? [next] : rows.slice(Math.min(from, to), Math.max(from, to) + 1), next);
      } else {
        anchor.current = next.rel;
        onSelectMany([next], next);
      }
    } else if (event.key === 'ArrowRight' && current?.is_dir) {
      event.preventDefault();
      if (!expanded.has(current.rel)) void toggle(current);
      else { const first = (children[current.rel] ?? [])[0]; if (first) { anchor.current = first.rel; onSelectMany([first], first); } }
    } else if (event.key === 'ArrowLeft' && current) {
      event.preventDefault();
      if (current.is_dir && expanded.has(current.rel)) void toggle(current);
      else if (current.rel.includes('/')) { const parent = rows.find(e => e.rel === current.rel.slice(0, current.rel.lastIndexOf('/'))); if (parent) { anchor.current = parent.rel; onSelectMany([parent], parent); } }
    } else if (event.key === 'Enter' && current) {
      event.preventDefault();
      if (current.is_dir) void toggle(current);
      else onOpen(current.rel, true);
    }
  };

  const row = (entry: Entry, depth: number) => {
    const open = expanded.has(entry.rel);
    const have = totals.get(entry.rel);
    const errors = have?.error ?? 0;
    const warnings = errors === 0 ? have?.warning ?? 0 : 0;

    return (
      <div key={entry.rel}>
        <div
          class={'tree-row' + (active === entry.rel ? ' active' : '') + (selection.includes(entry.rel) ? ' selected' : '') + (selected === entry.rel && selection.length > 1 ? ' focused' : '') + (dropOn === entry.rel ? ' drop' : '')}
          style={{ paddingLeft: 8 + depth * 14 }}
          data-rel={entry.rel}
          draggable={editing !== entry.rel}
          onMouseDown={() => { treeWasFocused.current = !!document.activeElement?.closest('.tree'); void prepareDragOut(entry); }}
          onDragStart={event => {
            dragged = entry;
            draggedAll = selection.includes(entry.rel) && selection.length > 1 ? visible().filter(e => selection.includes(e.rel)) : [entry];

            /* Several rows move together inside this window; one row can also be offered to another window or to Explorer. */
            if (draggedAll.length > 1) {
              event.dataTransfer?.setData('text/plain', `${draggedAll.length} items`);
              if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move';
              return;
            }

            void api.dragBegin(entry.rel, entry.is_dir).catch(() => undefined);
            event.dataTransfer?.setData('text/plain', entry.rel);

            /* A file that is ready is also offered to whatever it is dropped on outside the window, as a file with its own name. */
            const url = outgoing.get(entry.rel);
            const extension = entry.name.includes('.') ? entry.name.slice(entry.name.lastIndexOf('.') + 1).toLowerCase() : '';

            if (url) event.dataTransfer?.setData('DownloadURL', `${MIME[extension] ?? 'application/octet-stream'}:${entry.name}:${url}`);
            if (event.dataTransfer) event.dataTransfer.effectAllowed = url ? 'copyMove' : 'move';
          }}
          onDragEnd={() => { dragged = null; draggedAll = []; setDropOn(null); void api.dragEnd().catch(() => undefined); }}
          onDragOver={event => {
            /* A folder takes what is dropped on it; a file stands for the folder it is in. */
            const folder = entry.is_dir ? entry.rel : entry.rel.includes('/') ? entry.rel.slice(0, entry.rel.lastIndexOf('/')) : '';

            if ((dragged && droppable(draggedAll, folder).length > 0) || (!dragged && hasFiles(event.dataTransfer)) || fromOtherWindow()) { event.preventDefault(); event.stopPropagation(); setDropOn(entry.is_dir ? entry.rel : folder); }
          }}
          onDrop={event => {
            const folder = entry.is_dir ? entry.rel : entry.rel.includes('/') ? entry.rel.slice(0, entry.rel.lastIndexOf('/')) : '';

            event.preventDefault();
            event.stopPropagation();
            setDropOn(null);

            if (dragged && droppable(draggedAll, folder).length > 0) {
              if (folder) setExpanded(previous => new Set(previous).add(folder));
              onMove(droppable(draggedAll, folder), folder);
            } else if (!dragged && event.dataTransfer && hasFiles(event.dataTransfer)) {
              if (folder) setExpanded(previous => new Set(previous).add(folder));
              onDropFiles(event.dataTransfer, folder);
            } else if (fromOtherWindow() && event.dataTransfer?.getData('text/plain') === foreign!.rel) {
              if (folder) setExpanded(previous => new Set(previous).add(folder));
              onDropForeign(foreign!, folder);
            }

            dragged = null;
            draggedAll = [];
            foreign = null;
          }}
          onClick={event => {
            event.stopPropagation();
            stopSlowClick();

            (event.currentTarget.closest('.tree') as HTMLElement | null)?.focus({ preventScroll: true });

            const modifier = event.ctrlKey || event.metaKey;

            /* Shift+click selects the run of rows from where the last plain click was (with Ctrl as well, it is added to what was selected). Neither opens anything. */
            if (event.shiftKey) {
              const rows = visible();
              const from = rows.findIndex(e => e.rel === (anchor.current ?? selected));
              const to = rows.findIndex(e => e.rel === entry.rel);
              const span = from < 0 ? [entry] : rows.slice(Math.min(from, to), Math.max(from, to) + 1);

              if (anchor.current === null) anchor.current = entry.rel;

              onSelectMany(modifier ? [...rows.filter(e => selection.includes(e.rel) && !span.some(s => s.rel === e.rel)), ...span] : span, entry);
              return;
            }

            /* Ctrl+click adds the row to the selection, or takes it out if it is in. */
            if (modifier) {
              const rows = visible();
              const has = selection.includes(entry.rel);
              const next = has ? rows.filter(e => selection.includes(e.rel) && e.rel !== entry.rel) : rows.filter(e => selection.includes(e.rel) || e.rel === entry.rel);

              anchor.current = entry.rel;
              onSelectMany(next, has ? next[next.length - 1] ?? null : entry);
              return;
            }

            /* The second, slow click on what was already the one thing selected (and the tree had the focus): a rename is coming unless a double click follows. */
            /* Only on the name itself: a click on the arrow, the icon or the blank part of a row is never the start of a rename. */
            const onName = !!(event.target as Element | null)?.closest?.('.label');
            const again = onName && selection.length === 1 && selection[0] === entry.rel && treeWasFocused.current && editing !== entry.rel;

            anchor.current = entry.rel;
            onSelectMany([entry], entry);

            if (editing === entry.rel) return;

            if (again) {
              slowClick.current = window.setTimeout(() => setEditing(entry.rel), 650);
              return;
            }

            /* A folder opens and closes from its arrow or its icon, or with a double click; a click on its name only selects it (and, when it was already the one selected, renames it). */
            if (entry.is_dir) {
              if ((event.target as Element | null)?.closest?.('.chev-hit, svg')) void toggle(entry);
            } else {
              onOpen(entry.rel, false);
            }
          }}
          onDblClick={event => { event.stopPropagation(); stopSlowClick(); if (!entry.is_dir) onOpen(entry.rel, true); else void toggle(entry); }}
          onContextMenu={event => {
            event.preventDefault();
            event.stopPropagation();
            (event.currentTarget.closest('.tree') as HTMLElement | null)?.focus({ preventScroll: true });

            /* A right click on something already selected keeps the selection (the menu is for all of it); on anything else it selects that alone. */
            if (!selection.includes(entry.rel)) { anchor.current = entry.rel; onSelectMany([entry], entry); }

            onContext(entry, event.clientX, event.clientY);
          }}
        >
          {entry.is_dir ? <span class="chev-hit"><Chevron open={open} /></span> : <span style={{ width: 14 }} />}
          {entry.is_dir ? <FolderIcon open={open} /> : <FileIcon kind={entry.kind} />}
          {editing === entry.rel
            ? <RenameBox entry={entry} onDone={name => { setEditing(null); if (name !== null && name !== entry.name) onRename(entry, name); (document.querySelector('.tree') as HTMLElement | null)?.focus({ preventScroll: true }); }} />
            : <span class="label">{entry.name}</span>}
          {errors > 0 && <span class="badge error">{errors}</span>}
          {warnings > 0 && <span class="badge warning">{warnings}</span>}
        </div>
        {entry.is_dir && open && (children[entry.rel] ?? []).map(child => row(child, depth + 1))}
      </div>
    );
  };

  return (
    <div
      class={'tree' + (dropOn === '' ? ' drop' : '')}
      tabIndex={0}
      onKeyDown={onKeys}
      onClick={event => { anchor.current = null; onSelectMany([], null); (event.currentTarget as HTMLElement).focus({ preventScroll: true }); }}
      onDragEnter={event => lookForeign(event.dataTransfer)}
      onDragOver={event => { lookForeign(event.dataTransfer); if ((dragged && droppable(draggedAll, '').length > 0) || (!dragged && hasFiles(event.dataTransfer)) || fromOtherWindow()) { event.preventDefault(); setDropOn(''); } }}
      onDragLeave={event => { if (event.target === event.currentTarget) { setDropOn(null); if (!event.relatedTarget) foreign = null; } }}
      onDrop={event => {
        event.preventDefault();
        setDropOn(null);

        if (dragged && droppable(draggedAll, '').length > 0) onMove(droppable(draggedAll, ''), '');
        else if (!dragged && event.dataTransfer && hasFiles(event.dataTransfer)) onDropFiles(event.dataTransfer, '');
        else if (fromOtherWindow() && event.dataTransfer?.getData('text/plain') === foreign!.rel) onDropForeign(foreign!, '');

        dragged = null;
        draggedAll = [];
        foreign = null;
      }}
      onContextMenu={event => { event.preventDefault(); onContext(null, event.clientX, event.clientY); }}
    >
      {(children[''] ?? []).map(entry => row(entry, 0))}
    </div>
  );
}

/**
 * The name of a row as a text box (Explorer's rename): the name without its ending is selected, Enter or leaving the box keeps the new name, Escape keeps the old one. A name
 * Windows would refuse is not sent on: it is said at once and the old name stays.
 */
function RenameBox({ entry, onDone }: { entry: Entry; onDone: (name: string | null) => void }) {
  const box = useRef<HTMLInputElement>(null);
  const finished = useRef(false);

  useEffect(() => {
    const element = box.current;

    if (!element) return;

    element.focus();

    const dot = entry.is_dir ? -1 : entry.name.lastIndexOf('.');

    element.setSelectionRange(0, dot > 0 ? dot : entry.name.length);
  }, []);

  const finish = (keep: boolean) => {
    if (finished.current) return;

    finished.current = true;

    const name = (box.current?.value ?? '').trim();

    if (!keep || name === '') { onDone(null); return; }

    if (/[<>:"/\\|?*\u0000-\u001f]/.test(name) || name.endsWith('.')) {
      notify('A name cannot have any of < > : " / \\ | ? * or end with a dot.');
      onDone(null);
      return;
    }

    onDone(name);
  };

  return (
    <input
      ref={box}
      class="input tree-rename"
      value={entry.name}
      spellcheck={false}
      onClick={event => event.stopPropagation()}
      onDblClick={event => event.stopPropagation()}
      onMouseDown={event => event.stopPropagation()}
      onContextMenu={event => event.stopPropagation()}
      onKeyDown={event => {
        event.stopPropagation();

        if (event.key === 'Enter') { event.preventDefault(); finish(true); }
        else if (event.key === 'Escape') { event.preventDefault(); finish(false); }
      }}
      onBlur={() => finish(true)}
    />
  );
}
