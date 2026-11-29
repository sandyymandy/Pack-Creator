import { useEffect, useState } from 'preact/hooks';
import { api } from './api';
import { messageOf, notify } from './notify';
import type { AppUpdate } from './types';

const CHECKED = 'pc_update_checked';
const SKIPPED = 'pc_update_skipped';
const EVERY_MS = 12 * 60 * 60 * 1000;

function remembered(key: string): string {
  try { return localStorage.getItem(key) ?? ''; } catch { return ''; }
}

function remember(key: string, value: string): void {
  try { localStorage.setItem(key, value); } catch { /* the check is made again next time */ }
}

/** Looks on GitHub for a newer Pack Creator now, and returns what it found (the button in the settings). */
export async function checkForUpdate(): Promise<AppUpdate> {
  const update = await api.checkAppUpdate();

  remember(CHECKED, String(Date.now()));
  return update;
}

/**
 * Tells the person when a newer Pack Creator is out: a small note at the bottom right with what is new and an Install update button that does the rest (downloads it, checks it,
 * replaces the program and starts the new one). If it cannot be installed (the folder does not allow changes), it says why and the file can be downloaded instead. The check is made
 * when the program starts, and then at most twice a day; with no network it says nothing. Settings' Check now shows the same note.
 */
export function UpdateBanner() {
  const [update, setUpdate] = useState<AppUpdate | null>(null);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState('');

  /* Check now (in the settings) hands what it found to this note. */
  useEffect(() => {
    const show = (event: Event) => setUpdate((event as CustomEvent<AppUpdate>).detail);

    window.addEventListener('pc-update', show);
    return () => window.removeEventListener('pc-update', show);
  }, []);

  useEffect(() => {
    if (Date.now() - Number(remembered(CHECKED) || 0) < EVERY_MS) return;

    void checkForUpdate().then(found => { if (found.newer && remembered(SKIPPED) !== found.latest) setUpdate(found); }).catch(() => undefined);
  }, []);

  if (!update) return null;

  /* Everything is saved first, then the update is installed and the program restarts by itself. */
  const install = async () => {
    if (!update.asset || !update.asset_name) return;

    setBusy(true);
    setProblem('');
    window.dispatchEvent(new Event('pc-save-all'));
    await new Promise(resolve => setTimeout(resolve, 900));

    try {
      await api.installAppUpdate(update.asset, update.asset_name, update.digest);
    } catch (error) {
      setProblem(messageOf(error));
      setBusy(false);
    }
  };

  const download = async () => {
    setBusy(true);

    try {
      if (update.asset && update.asset_name) {
        notify(`Downloaded to ${await api.downloadAppUpdate(update.asset, update.asset_name)}. Close the Pack Creator, then run the new one.`, true);
      } else {
        await api.openReleasePage(update.url);
      }

      setUpdate(null);
    } catch (error) {
      notify(messageOf(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div class="update-banner" role="status">
      <div><b>Pack Creator {update.latest} is out</b> <span class="muted">(this is {update.current})</span></div>
      {update.notes && <div class="update-notes muted">{update.notes}</div>}
      {busy && !problem && <div class="muted">Installing: downloading it, then the Pack Creator restarts by itself. Your work is saved.</div>}
      {problem && <div class="update-problem">{problem}</div>}
      <div class="update-actions">
        {update.asset && <button class="btn primary small" disabled={busy} onClick={() => void install()}>{busy && !problem ? 'Installing…' : 'Install update'}</button>}
        {(problem || !update.asset) && <button class={'btn small' + (update.asset ? '' : ' primary')} disabled={busy && !problem} onClick={() => void download()}>{update.asset ? 'Download it instead' : 'Open the page'}</button>}
        <button class="btn ghost small" onClick={() => void api.openReleasePage(update.url).catch(error => notify(messageOf(error)))}>What is new</button>
        <button class="btn ghost small" disabled={busy && !problem} onClick={() => { remember(SKIPPED, update.latest); setUpdate(null); }}>Skip this version</button>
        <button class="btn ghost small" disabled={busy && !problem} onClick={() => setUpdate(null)}>Later</button>
      </div>
    </div>
  );
}
