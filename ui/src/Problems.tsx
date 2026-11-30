import { useEffect, useMemo, useRef, useState } from 'preact/hooks';
import { ContextMenu, type MenuItem } from './ContextMenu';
import { Chevron, SeverityIcon } from './icons';
import type { Diagnostic, Severity } from './types';

/** The rows have a fixed height each (a file's heading, a problem), which is what lets a pack with thousands of problems draw only the rows in view. */
const HEAD = 28;
const ITEM = 44;
const OVERSCAN = 6;

const ORDER: Record<Severity, number> = { error: 0, warning: 1, info: 2 };

interface Props {
  /** The height in pixels when it is open (the person can drag it). */
  height?: number;
  problems: Diagnostic[];
  /** The file open in the editor, for the "this file" view. */
  activeFile: string | null;
  checking: boolean;
  collapsed: boolean;
  onToggle: () => void;
  onJump: (problem: Diagnostic) => void;
  onFix: (problem: Diagnostic) => void;
  /** The repair that changes a whole file (a skeleton id written, an animation stamped again). */
  onAction: (problem: Diagnostic) => void;
  /** Every certain repair, of the pack (null) or of one file. */
  onFixAll: (file: string | null) => void;
  /** Set this problem aside: just it, its kind in its file, or its kind everywhere. */
  onIgnore: (problem: Diagnostic, how: 'one' | 'file' | 'kind') => void;
  /** Open the list of what is ignored. */
  onShowIgnored: () => void;
  /** Show a file in the file tree (its folders open, it is selected). */
  onReveal: (file: string) => void;
  onRecheck: () => void;
}

type Row = { kind: 'head'; file: string; count: number; open: boolean } | { kind: 'item'; problem: Diagnostic; key: string };

const keyOf = (p: Diagnostic) => `${p.file}|${p.line}:${p.column}|${p.code}|${p.message}`;
const nameOf = (file: string) => file.slice(file.lastIndexOf('/') + 1);

export function Problems({ problems, activeFile, checking, collapsed, height, onToggle, onJump, onFix, onAction, onFixAll, onIgnore, onShowIgnored, onReveal, onRecheck }: Props) {
  const [hidden, setHidden] = useState<Set<Severity>>(new Set());
  const [query, setQuery] = useState('');
  const [thisFile, setThisFile] = useState(false);
  const [closed, setClosed] = useState<Set<string>>(new Set());
  const [selected, setSelected] = useState<string | null>(null);
  /* The right click menu of a problem. */
  const [menu, setMenu] = useState<{ x: number; y: number; problem: Diagnostic } | null>(null);

  /* It goes away when anything outside it is pressed, on Escape and when the window loses the focus. */
  useEffect(() => {
    if (!menu) return;

    const close = () => setMenu(null);
    const outside = (event: Event) => { if (!(event.target instanceof Element) || !event.target.closest('.menu')) close(); };
    const escape = (event: KeyboardEvent) => { if (event.key === 'Escape') close(); };

    window.addEventListener('mousedown', outside, true);
    window.addEventListener('keydown', escape);
    window.addEventListener('blur', close);

    return () => {
      window.removeEventListener('mousedown', outside, true);
      window.removeEventListener('keydown', escape);
      window.removeEventListener('blur', close);
    };
  }, [menu]);

  const menuItems = (p: Diagnostic): MenuItem[] => {
    const items: MenuItem[] = [{ label: 'Go to the Problem', key: 'Enter', run: () => onJump(p) }];
    const inFile = problems.filter(q => q.file === p.file && (!!q.action?.bulk || !!q.fix?.safe)).length;

    if (p.fix) items.push({ label: p.fix.title, key: 'Alt+Enter', run: () => onFix(p) });
    else if (p.action) items.push({ label: p.action.title, key: 'Alt+Enter', run: () => onAction(p) });

    if (inFile > 1) items.push({ label: `Fix All in This File (${inFile})`, key: 'Ctrl+Alt+Enter', run: () => onFixAll(p.file) });

    items.push(
      'sep',
      { label: 'Ignore', run: () => onIgnore(p, 'one') },
      { label: 'Ignore in This File', run: () => onIgnore(p, 'file') },
      { label: 'Ignore This Kind of Problem', run: () => onIgnore(p, 'kind') },
      'sep',
      { label: 'Show File in the Tree', run: () => onReveal(p.file) },
      { label: 'Copy Message', run: () => void navigator.clipboard?.writeText(p.message).catch(() => undefined) },
      { label: 'Copy Path', run: () => void navigator.clipboard?.writeText(p.file).catch(() => undefined) },
    );

    return items;
  };
  const counts = useMemo(() => {
    const total: Record<Severity, number> = { error: 0, warning: 0, info: 0 };

    for (const p of problems) total[p.severity]++;

    return total;
  }, [problems]);

  /* The repairs that "fix all" makes: the certain quick fixes, and the whole-file actions. Not the guesses. */
  const certain = (p: Diagnostic) => !!p.action?.bulk || !!p.fix?.safe;
  const fixable = useMemo(() => problems.filter(certain).length, [problems]);

  /* What is shown: the severities that are on, the file in view (if asked), and what the search matches in the title, message, code or file. */
  const shown = useMemo(() => {
    const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);

    return problems
      .filter(p => !hidden.has(p.severity))
      .filter(p => !thisFile || p.file === activeFile)
      .filter(p => words.every(w => `${p.title} ${p.message} ${p.code} ${p.file}`.toLowerCase().includes(w)))
      .sort((a, b) => (a.file < b.file ? -1 : a.file > b.file ? 1 : 0) || ORDER[a.severity] - ORDER[b.severity] || a.line - b.line);
  }, [problems, hidden, query, thisFile, activeFile]);

  /* The rows: a heading for each file, and under it (unless folded) its problems. */
  const rows = useMemo(() => {
    const out: Row[] = [];
    const byFile = new Map<string, Diagnostic[]>();

    for (const p of shown) (byFile.get(p.file) ?? byFile.set(p.file, []).get(p.file)!).push(p);

    for (const [file, list] of byFile) {
      const open = !closed.has(file);

      out.push({ kind: 'head', file, count: list.length, open });

      if (open) for (const problem of list) out.push({ kind: 'item', problem, key: keyOf(problem) });
    }

    return out;
  }, [shown, closed]);

  const offsets = useMemo(() => {
    const at: number[] = [];
    let y = 0;

    for (const row of rows) { at.push(y); y += row.kind === 'head' ? HEAD : ITEM; }

    return { at, total: y };
  }, [rows]);

  const list = useRef<HTMLDivElement>(null);
  const [scroll, setScroll] = useState(0);
  const [viewport, setViewport] = useState(300);

  useEffect(() => {
    const element = list.current;

    if (!element) return;

    const measure = () => setViewport(element.clientHeight);
    const observer = new ResizeObserver(measure);

    measure();
    observer.observe(element);

    return () => observer.disconnect();
  }, [collapsed]);

  /* The rows in view: the first whose bottom is below the top of the view, to the last whose top is above its bottom. */
  let first = 0;

  while (first < rows.length && offsets.at[first] + (rows[first].kind === 'head' ? HEAD : ITEM) < scroll) first++;

  first = Math.max(0, first - OVERSCAN);

  let last = first;

  while (last < rows.length && offsets.at[last] < scroll + viewport) last++;

  last = Math.min(rows.length, last + OVERSCAN);

  const current = useMemo(() => shown.find(p => keyOf(p) === selected) ?? null, [shown, selected]);

  /* From the keyboard: Up and Down move through the problems, Enter goes to one, Alt+Enter makes its repair (as in IntelliJ IDEA) and Ctrl+Alt+Enter the certain repairs of its file. */
  const onKeys = (event: KeyboardEvent) => {
    if (shown.length === 0) return;

    const at = shown.findIndex(p => keyOf(p) === selected);

    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();

      const next = shown[Math.max(0, Math.min(shown.length - 1, at < 0 ? 0 : at + (event.key === 'ArrowDown' ? 1 : -1)))];

      setSelected(keyOf(next));

      /* The list scrolls to keep the one chosen in view. */
      const top = offsets.at[rows.findIndex(r => r.kind === 'item' && r.key === keyOf(next))];
      const element = list.current;

      if (element && top !== undefined) {
        if (top < element.scrollTop) element.scrollTop = top;
        else if (top + ITEM > element.scrollTop + element.clientHeight) element.scrollTop = top + ITEM - element.clientHeight;
      }
    } else if (event.key === 'Enter' && current) {
      event.preventDefault();

      if (event.altKey && event.ctrlKey) onFixAll(current.file);
      else if (event.altKey) { if (current.fix) onFix(current); else if (current.action) onAction(current); }
      else onJump(current);
    }
  };

  const filter = (severity: Severity) => (
    <span
      class="count"
      style={{ opacity: hidden.has(severity) ? 0.4 : 1, cursor: 'pointer' }}
      title={`Show or hide ${severity}s`}
      onClick={event => {
        event.stopPropagation();
        setHidden(previous => { const next = new Set(previous); next.has(severity) ? next.delete(severity) : next.add(severity); return next; });
      }}
    >
      <SeverityIcon severity={severity} /> {counts[severity]}
    </span>
  );

  const copy = () => {
    const text = shown.map(p => `${p.severity.toUpperCase()} ${p.file}:${p.line} ${p.title ? p.title + ': ' : ''}${p.message}`).join('\n');

    void navigator.clipboard?.writeText(text).catch(() => undefined);
  };

  return (
    <div class={'problems' + (collapsed ? ' collapsed' : '')} style={collapsed || !height ? undefined : { height }} onContextMenu={event => event.preventDefault()}>
      <div class="problems-head" onClick={onToggle}>
        <Chevron open={!collapsed} />
        <span class="title">Problems</span>
        {filter('error')}
        {filter('warning')}
        {filter('info')}
        <span class="grow" />
        {checking && <span class="muted">Checking…</span>}
        {!collapsed && (
          <>
            <input class="input small-select problems-search" placeholder="Search problems…" value={query} onClick={event => event.stopPropagation()} onInput={event => setQuery((event.target as HTMLInputElement).value)} />
            <button class={'btn ghost small' + (thisFile ? ' on' : '')} title="Only the problems of the file in the editor" onClick={event => { event.stopPropagation(); setThisFile(v => !v); }}>This file</button>
            <button class="btn ghost small" title="Copy what is listed" onClick={event => { event.stopPropagation(); copy(); }}>Copy</button>
            <button class="btn ghost small" title="The problems set aside on purpose" onClick={event => { event.stopPropagation(); onShowIgnored(); }}>Ignored…</button>
          </>
        )}
        {fixable > 0 && <button class="btn small" title="Make every repair that is certain (a length worked out from the file, a skeleton id written, a capital letter): not the guesses. Ctrl+Alt+Enter" onClick={event => { event.stopPropagation(); onFixAll(null); }}>Fix all ({fixable})</button>}
        <button class="btn ghost small" onClick={event => { event.stopPropagation(); onRecheck(); }}>Check the whole pack</button>
      </div>

      {!collapsed && (
        <div class="problems-body">
          <div class="problems-list" ref={list} tabIndex={0} onKeyDown={onKeys} onScroll={event => setScroll((event.currentTarget as HTMLDivElement).scrollTop)}>
            {problems.length === 0 && !checking && <div class="ok-line">No problems found.</div>}
            {problems.length > 0 && shown.length === 0 && <div class="muted" style="padding:14px">Nothing matches the filters.</div>}
            <div style={{ height: offsets.total, position: 'relative' }}>
              {rows.slice(first, last).map((row, offset) => {
                const top = offsets.at[first + offset];

                if (row.kind === 'head') {
                  return (
                    <div key={'h' + row.file} class="problem-file" style={{ top }} onClick={() => setClosed(previous => { const next = new Set(previous); next.has(row.file) ? next.delete(row.file) : next.add(row.file); return next; })}>
                      <Chevron open={row.open} />
                      <span class="file-name">{nameOf(row.file)}</span>
                      <span class="muted file-path">{row.file}</span>
                      <span class="chip">{row.count}</span>
                    </div>
                  );
                }

                const p = row.problem;

                return (
                  <div key={row.key} class={'problem' + (row.key === selected ? ' selected' : '')} style={{ top }} title={p.message} onClick={() => { setSelected(row.key); onJump(p); }} onContextMenu={event => { event.preventDefault(); event.stopPropagation(); setSelected(row.key); setMenu({ x: event.clientX, y: event.clientY, problem: p }); }}>
                    <SeverityIcon severity={p.severity} />
                    <span class="msg">
                      <span class="ptitle">{p.title || p.code}</span>
                      <span class="pmessage">{p.message}</span>
                    </span>
                    {p.fix && <button class="btn small" title={`${p.fix.title} (Alt+Enter)`} onClick={event => { event.stopPropagation(); onFix(p); }}>Fix</button>}
                    {!p.fix && p.action && <button class="btn small" title={`${p.action.title} (Alt+Enter)`} onClick={event => { event.stopPropagation(); onAction(p); }}>Fix</button>}
                    <span class="where">line {p.line}</span>
                  </div>
                );
              })}
            </div>
          </div>

          {current && (
            <div class="problem-detail">
              <div class="detail-head">
                <SeverityIcon severity={current.severity} />
                <strong class="detail-title">{current.title || current.code}</strong>
                <button class="icon-x" title="Close" aria-label="Close" onClick={() => setSelected(null)}>✕</button>
              </div>
              <span class="code detail-code">{current.code}</span>
              <p class="detail-message">{current.message}</p>
              {current.help && <div class="detail-help"><span class="label">What to do</span>{current.help}</div>}
              <div class="detail-actions">
                {current.fix && <button class="btn small primary" title="Alt+Enter" onClick={() => onFix(current)}>{current.fix.title}</button>}
                {!current.fix && current.action && <button class="btn small primary" title="Alt+Enter" onClick={() => onAction(current)}>{current.action.title}</button>}
                <button class="btn small" onClick={() => onJump(current)}>Go to it</button>
                {problems.filter(p => p.file === current.file && certain(p)).length > 1 && <button class="btn small" title="Every certain repair in this file (Ctrl+Alt+Enter)" onClick={() => onFixAll(current.file)}>Fix all in this file</button>}
              </div>
              <div class="detail-ignore">
                <span class="muted">Ignore</span>
                <button class="link" title="Do not show this problem again" onClick={() => onIgnore(current, 'one')}>this one</button>
                <button class="link" title={`Do not show ${current.code} in ${current.file} again`} onClick={() => onIgnore(current, 'file')}>in this file</button>
                <button class="link" title={`Do not show ${current.code} anywhere in the project again`} onClick={() => onIgnore(current, 'kind')}>this kind</button>
              </div>
            </div>
          )}
        </div>
      )}
      {menu && <ContextMenu x={menu.x} y={menu.y} items={menuItems(menu.problem)} onClose={() => setMenu(null)} />}
    </div>
  );
}
