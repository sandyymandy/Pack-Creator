import { useState } from 'preact/hooks';
import { countWords, KINDS, rangeWords } from './marketApi';
import type { MarketView, Page } from './marketApi';

/** The page as the game's Packs screen draws it: the card in Browse, or the pack's own page. Close to it, not the same pixels. */
export function Preview({ page, view, urlOf }: { page: Page; view: MarketView; urlOf: (name: string) => string }) {
  const [mode, setMode] = useState<'card' | 'page'>('page');
  const [shown, setShown] = useState(0);
  const gallery = view.pictures.gallery;
  const big = gallery.length ? urlOf(gallery[Math.min(shown, gallery.length - 1)].name) : urlOf('thumbnail.png');
  const kinds = KINDS.filter(k => view.contents[k[0]]);
  const needs = page.dependencies.filter(d => d.id.trim());

  return (
    <div class="form-card">
      <div class="form-head">
        <h3>Preview</h3>
        <span class="seg-group" style="margin-left:auto">
          <button class={'seg' + (mode === 'card' ? ' on' : '')} onClick={() => setMode('card')}>Card</button>
          <button class={'seg' + (mode === 'page' ? ' on' : '')} onClick={() => setMode('page')}>Page</button>
        </span>
      </div>

      {mode === 'card' ? (
        <div class="gp-screen gp-card-wrap">
          <div class="gp-card">
            {urlOf('thumbnail.png') ? <img class="gp-thumb" src={urlOf('thumbnail.png')} /> : <div class="gp-thumb gp-empty">No thumbnail</div>}
            <div class="gp-card-text">
              <div class="gp-title">{page.name || 'No name yet'}</div>
              <div class="gp-small">by {page.author || '?'}</div>
              <div class="gp-summary">{page.summary || 'No summary yet'}</div>
              <div class="gp-row">{kinds.map(k => <span key={k[0]} class="gp-kind">{k[1]}</span>)}</div>
            </div>
            <button class="gp-btn">Install</button>
          </div>
        </div>
      ) : (
        <div class="gp-screen gp-page">
          <div class="gp-left">
            {big ? <img class="gp-big" src={big} /> : <div class="gp-big gp-empty">No pictures yet</div>}
            {gallery.length > 1 && (
              <div class="gp-row">
                {gallery.map((p, i) => <img key={p.name} class={'gp-strip' + (i === Math.min(shown, gallery.length - 1) ? ' on' : '')} src={urlOf(p.name)} onClick={() => setShown(i)} />)}
              </div>
            )}
            <div class="gp-panel">
              <div class="gp-head">Versions</div>
              <div class="gp-version"><span>{page.version}</span><span>{page.changes || 'No notes'}</span></div>
            </div>
          </div>
          <div class="gp-right">
            <div class="gp-title gp-name">{page.name || 'No name yet'}</div>
            <div class="gp-small">by {page.author || '?'} · version {page.version}</div>
            {page.tags.length > 0 && <div class="gp-row">{page.tags.map(t => <span key={t} class="gp-tag">{t}</span>)}</div>}
            <div><button class="gp-btn">Install</button></div>
            <div class="gp-small">
              Works with Pleasure Horizons {rangeWords(page.ph)}.
              {needs.length > 0 && <><br />Needs {needs.map(n => `${n.id} (${rangeWords(n.version)})`).join(', ')}.</>}
            </div>
            <div class="gp-panel">
              <div class="gp-head">What's inside</div>
              {kinds.map(k => <div key={k[0]} class="gp-row"><span class="gp-kind">{k[1]}</span><span>{countWords(k[0], view.contents[k[0]])}</span></div>)}
            </div>
            {page.description.trim() && (
              <div class="gp-panel">
                <div class="gp-head">About</div>
                {page.description.split(/\n\s*\n/).map((para, i) => <p key={i}>{para}</p>)}
              </div>
            )}
            {page.credits.some(c => c.trim()) && (
              <div class="gp-panel">
                <div class="gp-head">Credits</div>
                {page.credits.filter(c => c.trim()).map((c, i) => <div key={i}>{c}</div>)}
              </div>
            )}
          </div>
        </div>
      )}
      <div class="hint" style="margin-top:8px">As the Packs screen draws it, with the pictures and words on this page.</div>
    </div>
  );
}
