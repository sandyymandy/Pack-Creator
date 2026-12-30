import type { ComponentChildren } from 'preact';
import { useEffect, useRef, useState } from 'preact/hooks';
import { pickFile } from '../api';
import { messageOf, notify } from '../notify';
import { fitPicture, joinRange, market, rangeWords, splitRange, countWords, KINDS } from './marketApi';
import type { MarketView, Page, Picture, Problem } from './marketApi';
import { Preview } from './Preview';
import './market.css';

const TAG = /^[a-z0-9 _-]{1,24}$/;

/** Keeps what was typed on the page and is not saved yet; the export waits for it. */
let pending: (() => Promise<void>) | null = null;

export async function flushMarket(): Promise<void> {
  await pending?.();
}

/** The pack's page on the marketplace: its words, pictures and the packs it needs, kept as they are typed, with a preview the way the Packs screen draws it. */
export function MarketPage({ onExport, onView }: { onExport: () => void; onView?: (view: MarketView) => void }) {
  const [view, setView] = useState<MarketView | null>(null);
  const [page, setPage] = useState<Page | null>(null);
  const [urls, setUrls] = useState<Record<string, string>>({});
  const [failed, setFailed] = useState<string | null>(null);
  const timer = useRef<number>();
  const latest = useRef<Page | null>(null);

  const show = async (next: MarketView, keepWords = true) => {
    setView(next);
    onView?.(next);
    if (!keepWords) setPage(next.page);

    const pictures = [next.pictures.thumbnail, ...next.pictures.gallery].filter((p): p is Picture => p !== null);
    const loaded: Record<string, string> = {};

    for (const picture of pictures) loaded[picture.name] = await market.picture(picture.name).catch(() => '');

    setUrls(loaded);
  };

  useEffect(() => {
    const flush = async () => {
      if (timer.current === undefined || !latest.current) return;

      window.clearTimeout(timer.current);
      timer.current = undefined;
      await market.save(latest.current).catch(error => notify(messageOf(error)));
    };

    pending = flush;
    void market.page().then(next => show(next, false)).catch(error => setFailed(messageOf(error)));
    return () => {
      if (pending === flush) pending = null;
      void flush();
    };
  }, []);

  if (failed) return <div class="form-pane"><div class="form-note">{failed}</div></div>;
  if (!view || !page) return <div class="form-pane" />;

  const change = (patch: Partial<Page>) => {
    const next = { ...page, ...patch };

    setPage(next);
    latest.current = next;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      timer.current = undefined;
      void market.save(next).then(saved => { setView(saved); onView?.(saved); }).catch(error => notify(messageOf(error)));
    }, 350);
  };

  const urlOf = (name: string) => urls[name] ?? '';

  const run = (work: Promise<MarketView>) => void work.then(next => show(next)).catch(error => notify(messageOf(error)));

  const choose = async (slot: string) => {
    const path = await pickFile(slot === 'thumbnail.png' ? 'Choose the thumbnail' : 'Choose a picture for the gallery', slot === 'thumbnail.png' ? ['png'] : ['png', 'gif']);

    if (path) run(market.putFile(slot, path));
  };

  const scale = async (name: string) => {
    const thumbnail = name === 'thumbnail.png';

    try {
      run(market.putData(name, await fitPicture(urlOf(name), thumbnail ? 512 : 1920, thumbnail)));
    } catch (error) {
      notify(messageOf(error));
    }
  };

  const problemsOf = (field: string) => view.problems.filter(p => p.field === field);
  const bad = (field: string) => (problemsOf(field).length > 0 ? ' bad' : '');
  const range = splitRange(page.ph);

  return (
    <div class="form-pane market">
      <div class="market-grid">
        <div class="market-col">
          {view.problems.length > 0 && <ProblemList problems={view.problems} onScale={scale} />}

          <div class="form-card">
            <div class="form-head"><h3>The pack</h3><span class="hint" style="margin-left:auto">Kept with the project, not in the pack</span></div>
            <div class="market-pair">
              <Field label="Name" count={[page.name, 60]} problems={problemsOf('name')}>
                <input class={'input' + bad('name')} value={page.name} onInput={e => change({ name: value(e) })} />
              </Field>
              <Field label="Author" count={[page.author, 40]} problems={problemsOf('author')}>
                <input class={'input' + bad('author')} value={page.author} onInput={e => change({ author: value(e) })} />
              </Field>
              <Field label="Id" hint="Lower case. Stays the same for every version" problems={problemsOf('id')}>
                <input class={'input' + bad('id')} value={page.id} onInput={e => change({ id: value(e) })} />
              </Field>
              <Field label="Version" hint="Raise it for each new upload" problems={problemsOf('version')}>
                <input class={'input' + bad('version')} value={page.version} placeholder="1.0.0" onInput={e => change({ version: value(e) })} />
              </Field>
            </div>
            <Field label="Works with Pleasure Horizons" problems={problemsOf('ph')}>
              {range ? (
                <div class="market-range">
                  <span class="hint">from</span>
                  <input class={'input' + bad('ph')} value={range.from} placeholder="1.0.0" onInput={e => change({ ph: joinRange(value(e), range.before) })} />
                  <span class="hint">before</span>
                  <input class={'input' + bad('ph')} value={range.before} placeholder="any later" onInput={e => change({ ph: joinRange(range.from, value(e)) })} />
                  <span class="hint grow-text">{rangeWords(page.ph)}</span>
                </div>
              ) : (
                <input class={'input' + bad('ph')} value={page.ph} onInput={e => change({ ph: value(e) })} />
              )}
            </Field>
          </div>

          <div class="form-card">
            <h3>Words</h3>
            <Field label="Summary" count={[page.summary, 140]} hint="One line, on the card in Browse" problems={problemsOf('summary')}>
              <input class={'input' + bad('summary')} value={page.summary} onInput={e => change({ summary: value(e) })} />
            </Field>
            <Field label="Description" count={[page.description, 4000]} hint="On the pack page. A blank line starts a new paragraph" problems={problemsOf('description')}>
              <textarea class={'input' + bad('description')} rows={5} value={page.description} onInput={e => change({ description: value(e) })} />
            </Field>
            <Field label="What's new in this version" count={[page.changes, 1000]} problems={problemsOf('changes')}>
              <input class={'input' + bad('changes')} value={page.changes} onInput={e => change({ changes: value(e) })} />
            </Field>
          </div>

          <Tags tags={page.tags} problems={problemsOf('tags')} onChange={tags => change({ tags })} />
        </div>

        <div class="market-col">
          <div class="form-card">
            <div class="form-head"><h3>Pictures</h3><span class="hint" style="margin-left:auto">PNG, or GIF in the gallery. Drag to change the order</span></div>
            <div class="market-pictures">
              <div class="market-thumb-slot">
                {view.pictures.thumbnail
                  ? <img class={'market-thumb' + (problemsOf('thumbnail').length ? ' bad' : '')} src={urlOf('thumbnail.png')} title="Click to change it" onClick={() => void choose('thumbnail.png')} />
                  : <button class="market-slot market-thumb" onClick={() => void choose('thumbnail.png')}>＋ Thumbnail</button>}
                <span class="hint">Thumbnail, square, at most 512 px</span>
              </div>
              <Gallery view={view} urlOf={urlOf} onAdd={() => void choose('new')} onRemove={name => run(market.remove(name))} onOrder={order => run(market.order(order))} />
            </div>
          </div>

          <Needs needs={page.dependencies} problems={problemsOf('dependencies')} onChange={dependencies => change({ dependencies })} />

          <div class="form-card">
            <div class="form-head"><h3>What's inside</h3><span class="hint" style="margin-left:auto">Counted from the files</span></div>
            <div class="market-inside">
              {KINDS.filter(k => view.contents[k[0]]).map(k => <span key={k[0]}><span class="market-kind">{k[1]}</span> {countWords(k[0], view.contents[k[0]])}</span>)}
            </div>
            <div class="hint">You don't fill this in: the export counts it again.</div>
          </div>

          <Credits credits={page.credits} problems={problemsOf('credits')} onChange={credits => change({ credits })} />
        </div>

        <div class="market-col">
          <Preview page={page} view={view} urlOf={urlOf} />
          <div class="market-export">
            <button class="btn primary" onClick={onExport}>Export .phpack</button>
            <span class="hint">Saved as {view.file_name} in {view.export_dir}</span>
          </div>
        </div>
      </div>
    </div>
  );
}

function value(event: Event): string {
  return (event.target as HTMLInputElement).value;
}

function Field({ label, count, hint, problems, children }: { label: string; count?: [string, number]; hint?: string; problems: Problem[]; children: ComponentChildren }) {
  const length = count ? [...count[0]].length : 0;

  return (
    <div class="field">
      <label class="market-label">{label}{count && <span class={length > count[1] ? 'market-over' : ''}>{length} / {count[1]}</span>}</label>
      {children}
      {hint && <span class="hint">{hint}</span>}
      {problems.map(p => <span key={p.message} class="inline-problem">{p.message}</span>)}
    </div>
  );
}

function ProblemList({ problems, onScale }: { problems: Problem[]; onScale: (name: string) => void }) {
  return (
    <div class="form-card market-problems">
      <div class="form-head"><h3>Before it can be exported</h3><span class="badge error" style="margin-left:auto">{problems.length}</span></div>
      {problems.map(p => (
        <div key={p.field + p.message} class="market-problem">
          <span class="market-dot">●</span>
          <span class="grow-text">{p.message}</span>
          {/\b(at most \d+ px|must be square)/.test(p.message) && (p.field === 'thumbnail' || /^\d\.png$/.test(p.field)) && (
            <button class="btn small" onClick={() => onScale(p.field === 'thumbnail' ? 'thumbnail.png' : p.field)}>{p.message.includes('square') ? 'Cut it square' : 'Scale it down'}</button>
          )}
        </div>
      ))}
    </div>
  );
}

function Gallery({ view, urlOf, onAdd, onRemove, onOrder }: { view: MarketView; urlOf: (name: string) => string; onAdd: () => void; onRemove: (name: string) => void; onOrder: (order: string[]) => void }) {
  const names = view.pictures.gallery.map(p => p.name);
  const [dragging, setDragging] = useState<string | null>(null);
  const [over, setOver] = useState<string | null>(null);

  /* A picture is dragged with the pointer (the window takes the browser's own drag and drop for files). */
  const drop = () => {
    if (dragging && over && dragging !== over) {
      const order = names.filter(n => n !== dragging);

      order.splice(order.indexOf(over) + (names.indexOf(over) > names.indexOf(dragging) ? 1 : 0), 0, dragging);
      onOrder(order);
    }
    setDragging(null);
    setOver(null);
  };

  useEffect(() => {
    if (!dragging) return;

    const up = () => drop();

    window.addEventListener('pointerup', up);
    return () => window.removeEventListener('pointerup', up);
  });

  return (
    <div class="market-gallery-wrap">
      <div class="market-gallery">
        {view.pictures.gallery.map(p => (
          <div
            key={p.name}
            class={'market-shot' + (view.problems.some(q => q.field === p.name) ? ' bad' : '') + (dragging === p.name ? ' dragging' : '') + (over === p.name && dragging && dragging !== p.name ? ' over' : '')}
            onPointerDown={event => { if (event.button === 0) { event.preventDefault(); setDragging(p.name); } }}
            onPointerEnter={() => { if (dragging) setOver(p.name); }}
            title={`${p.width ?? '?'} × ${p.height ?? '?'}`}
          >
            <img src={urlOf(p.name)} draggable={false} />
            {p.name.endsWith('.gif') && <span class="market-gif">GIF</span>}
            <button class="market-x" title="Take it off" onPointerDown={event => event.stopPropagation()} onClick={() => onRemove(p.name)}>×</button>
          </div>
        ))}
        {names.length < 8 && <button class="market-slot market-shot" onClick={onAdd}>＋ Add</button>}
      </div>
      <span class="hint">Gallery: {names.length} of 8, at most 1920 px a side</span>
    </div>
  );
}

function Tags({ tags, problems, onChange }: { tags: string[]; problems: Problem[]; onChange: (tags: string[]) => void }) {
  const [typed, setTyped] = useState('');
  const add = () => {
    const tag = typed.trim().toLowerCase();

    if (!tag) return;
    if (!TAG.test(tag)) { notify('A tag may only have lower-case letters, digits, spaces, _ and -, up to 24.'); return; }
    if (!tags.includes(tag)) onChange([...tags, tag]);
    setTyped('');
  };

  return (
    <div class="form-card">
      <div class="form-head"><h3>Tags</h3><span class="hint" style="margin-left:auto">{tags.length} of 10</span></div>
      <div class="market-tags">
        {tags.map(tag => <span key={tag} class="market-chip">{tag}<button title="Take it off" onClick={() => onChange(tags.filter(t => t !== tag))}>×</button></span>)}
        {tags.length < 10 && <input class="input market-tag-input" value={typed} placeholder="Add a tag" onInput={e => setTyped(value(e))} onKeyDown={e => { if (e.key === 'Enter' || e.key === ',') { e.preventDefault(); add(); } }} onBlur={add} />}
      </div>
      {problems.map(p => <span key={p.message} class="inline-problem">{p.message}</span>)}
    </div>
  );
}

function Needs({ needs, problems, onChange }: { needs: Page['dependencies']; problems: Problem[]; onChange: (needs: Page['dependencies']) => void }) {
  const set = (i: number, patch: Partial<Page['dependencies'][number]>) => onChange(needs.map((n, j) => (j === i ? { ...n, ...patch } : n)));

  return (
    <div class="form-card">
      <div class="form-head"><h3>Packs it needs</h3><button class="btn small" style="margin-left:auto" onClick={() => onChange([...needs, { id: '', version: '' }])}>＋ Add</button></div>
      {needs.length === 0 && <div class="hint">None. Add the id of any marketplace pack this one needs; the game installs it with this one.</div>}
      {needs.map((need, i) => {
        const range = splitRange(need.version);

        return (
          <div key={i} class="market-need">
            <input class="input" placeholder="its id" value={need.id} onInput={e => set(i, { id: value(e) })} />
            <span class="hint">from</span>
            <input class="input market-short" placeholder="any" value={range ? range.from : need.version} onInput={e => set(i, { version: range ? joinRange(value(e), range.before) : value(e) })} />
            <span class="hint grow-text">{rangeWords(need.version)}</span>
            <button class="btn small ghost" onClick={() => onChange(needs.filter((_, j) => j !== i))}>Remove</button>
          </div>
        );
      })}
      {problems.map(p => <span key={p.message} class="inline-problem">{p.message}</span>)}
    </div>
  );
}

function Credits({ credits, problems, onChange }: { credits: string[]; problems: Problem[]; onChange: (credits: string[]) => void }) {
  return (
    <div class="form-card">
      <div class="form-head"><h3>Credits</h3><button class="btn small" style="margin-left:auto" disabled={credits.length >= 20} onClick={() => onChange([...credits, ''])}>＋ Add a line</button></div>
      {credits.length === 0 && <div class="hint">Who made what, one line each. Shown at the end of the pack page.</div>}
      {credits.map((line, i) => (
        <div key={i} class="market-credit">
          <input class="input" value={line} maxLength={120} onInput={e => onChange(credits.map((c, j) => (j === i ? value(e) : c)))} />
          <button class="btn small ghost" title="Take this line off" onClick={() => onChange(credits.filter((_, j) => j !== i))}>×</button>
        </div>
      ))}
      {problems.map(p => <span key={p.message} class="inline-problem">{p.message}</span>)}
    </div>
  );
}
