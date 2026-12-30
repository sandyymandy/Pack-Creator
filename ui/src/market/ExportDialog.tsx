import { useEffect, useState } from 'preact/hooks';
import { Dialog } from '../Dialogs';
import { messageOf, notify } from '../notify';
import { market, rangeWords, sizeWords, whenWords } from './marketApi';
import type { Exported, MarketView, PackError, Problem } from './marketApi';
import { flushMarket } from './MarketPage';
import './market.css';

const PAGE_FIELDS = ['id', 'version', 'name', 'author', 'summary', 'description', 'changes', 'ph', 'tags', 'credits'];

/** Export .phpack: the checks first, then one file to send to Mandy. Errors stop it; nothing is written until they are fixed. */
export function ExportDialog({ onClose, onShowPage }: { onClose: () => void; onShowPage: () => void }) {
  const [view, setView] = useState<MarketView | null>(null);
  const [packErrors, setPackErrors] = useState<PackError[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState<Exported | null>(null);

  useEffect(() => {
    void flushMarket()
      .then(() => Promise.all([market.page(), market.packErrors()]))
      .then(([page, errors]) => { setView(page); setPackErrors(errors); })
      .catch(error => { notify(messageOf(error)); onClose(); });
  }, []);

  if (done) {
    return (
      <Dialog title="Exported" onClose={onClose}>
        <div class="export-rows">
          <div style="margin-bottom:6px"><b>{done.path.split(/[\\/]/).pop()}</b>, {sizeWords(done.size)}</div>
          <div class="muted">{done.contents}, {done.files} files.</div>
          <p class="muted">Send this file to Mandy on Discord. He looks it over and, if it's accepted, puts it on the marketplace. To change it later, raise the version and export again.</p>
        </div>
        <div class="export-foot">
          <button class="btn" onClick={() => void market.showExport(done.path).catch(error => notify(messageOf(error)))}>Show the file</button>
          <span class="hint" />
          <button class="btn primary" onClick={onClose}>Done</button>
        </div>
      </Dialog>
    );
  }

  if (!view || !packErrors) return <Dialog title="Export .phpack" onClose={onClose}><div class="muted">Checking the pack…</div></Dialog>;

  const of = (test: (p: Problem) => boolean) => view.problems.filter(p => p.error && test(p));
  const pageProblems = of(p => PAGE_FIELDS.includes(p.field) || p.field === 'dependencies');
  const pictureProblems = of(p => p.field === 'thumbnail' || /^\d\.(png|gif)$/.test(p.field));
  const fileProblems = of(p => p.field === 'pack');
  const thumbnail = view.pictures.thumbnail;
  const gallery = view.pictures.gallery;
  const needs = view.page.dependencies.filter(d => d.id.trim());
  const blocked = packErrors.length + pageProblems.length + pictureProblems.length + fileProblems.length;

  const exportNow = async () => {
    setBusy(true);

    try {
      setDone(await market.export());
    } catch (error) {
      notify(messageOf(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog title={blocked ? "Can't export yet" : `Export ${view.file_name}`} onClose={onClose}>
      <div class="export-note">
        {blocked
          ? `Fix ${blocked === 1 ? 'this' : 'these'} and export again. Nothing was written.`
          : 'Everything the marketplace needs is checked first. The file holds the pack, its page and pictures, and a seal that the game checks.'}
      </div>
      <div class="export-rows">
        <Row
          state={packErrors.length ? 'error' : 'ok'}
          title={packErrors.length ? `The pack has ${packErrors.length} error${packErrors.length === 1 ? '' : 's'}` : "The pack's checks"}
          lines={packErrors.length ? packErrors.slice(0, 4).map(e => `${e.file}${e.line ? `, line ${e.line}` : ''}: ${e.message}`).concat(packErrors.length > 4 ? [`and ${packErrors.length - 4} more, in Problems`] : []) : ['No errors']}
        />
        <Row state={pageProblems.length ? 'error' : 'ok'} title="The marketplace page" lines={pageProblems.length ? pageProblems.map(p => p.message) : ['Name, author, summary and version']} />
        <Row
          state={pictureProblems.length ? 'error' : 'ok'}
          title="Pictures"
          lines={pictureProblems.length ? pictureProblems.map(p => p.message) : [`Thumbnail ${thumbnail?.width} × ${thumbnail?.height}; ${gallery.length} gallery picture${gallery.length === 1 ? '' : 's'}`]}
        />
        {fileProblems.length > 0 && <Row state="error" title="The pack's files" lines={fileProblems.map(p => p.message)} />}
        <Row state="ok" title="What's inside" lines={[`${view.contents_text}, counted from the files`]} />
        <Row state="ok" title="Packs it needs" lines={[needs.length ? needs.map(n => `${n.id} (${rangeWords(n.version)})`).join(', ') : 'None']} />
        {view.exported_before !== null && !blocked && (
          <Row state="warning" title="This version is already exported" lines={[`${view.file_name} was made ${whenWords(view.exported_before)}. Exporting writes over it; raise the version if Mandy has it already.`]} />
        )}
      </div>
      <div class="export-foot">
        <span class="hint" title={view.export_dir}>{blocked ? '' : `Saved in ${view.export_dir}`}</span>
        <button class="btn ghost" onClick={onClose}>{blocked ? 'Close' : 'Cancel'}</button>
        {blocked
          ? pageProblems.length + pictureProblems.length > 0 && <button class="btn primary" onClick={() => { onShowPage(); onClose(); }}>Show the page</button>
          : <button class="btn primary" disabled={busy} onClick={() => void exportNow()}>{busy ? 'Exporting…' : 'Export'}</button>}
      </div>
    </Dialog>
  );
}

function Row({ state, title, lines }: { state: 'ok' | 'error' | 'warning'; title: string; lines: string[] }) {
  return (
    <div class="export-row">
      <span class={'export-mark ' + state}>{state === 'ok' ? '✓' : state === 'error' ? '✕' : '!'}</span>
      <div>
        <div>{title}</div>
        {lines.map(line => <div key={line} class="hint">{line}</div>)}
      </div>
    </div>
  );
}
