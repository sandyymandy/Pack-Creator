import { useEffect, useState } from 'preact/hooks';
import { api } from './api';
import { Dialog } from './Dialogs';
import { messageOf, notify } from './notify';
import type { JournalView } from './types';

const when = (at: number) => new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' });

/**
 * Everything that was done to the project's files, newest at the top, as in Blender's Undo History. Pick a step to go back (or forward) to the project as it was right after it;
 * the steps above the one picked can be done again until something new is done.
 */
export function UndoHistoryDialog({ onClose, onJump }: { onClose: () => void; onJump: (cursor: number) => Promise<void> }) {
  const [view, setView] = useState<JournalView | null>(null);

  const load = () => api.journalView().then(setView).catch(error => notify(messageOf(error)));

  useEffect(() => { void load(); }, []);

  const go = async (cursor: number) => {
    await onJump(cursor);
    await load();
  };

  return (
    <Dialog title="Undo history" onClose={onClose}>
      <p class="muted" style="margin-top:0">Every change to the project, in order. Click a step to go back to how the project was right after it. Ctrl+Z and Ctrl+Y move one step at a time.</p>
      {!view && <p class="muted">Reading the history…</p>}
      {view && view.steps.length === 0 && <p class="muted">Nothing has been done yet.</p>}
      {view && view.steps.length > 0 && (
        <div class="undo-list">
          <button class={'undo-step original' + (view.cursor === 0 ? ' now' : '')} onClick={() => void go(0)}>
            <span class="what">The project as it was opened</span>
          </button>
          {view.steps.map((step, index) => ({ step, index })).reverse().map(({ step, index }) => (
            <button key={step.id} class={'undo-step' + (index < view.cursor ? ' done' : ' undone') + (index + 1 === view.cursor ? ' now' : '')} onClick={() => void go(index + 1)} title={`${step.files} file${step.files === 1 ? '' : 's'}`}>
              <span class="what">{step.label}</span>
              <span class="muted when">{when(step.at)}</span>
            </button>
          ))}
        </div>
      )}
      <div class="foot"><button class="btn primary" onClick={onClose}>Close</button></div>
    </Dialog>
  );
}
