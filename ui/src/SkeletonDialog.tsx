import { useEffect, useState } from 'preact/hooks';
import { api } from './api';
import { Dialog } from './Dialogs';
import { messageOf, notify } from './notify';
import type { SkeletonPlan } from './types';

/**
 * Skeleton ids: the one string on a model, and on every animation file made for it, that says which rig it is (`pleasurehorizons:jenny`). The game compares these and
 * nothing else to decide who may play a clip or fill a scene role. The grouping is shown once: girls on one id share a rig; a girl whose model is built differently gets an id
 * of her own by typing one. Writing the ids keeps a copy of every file as it was and changes nothing else.
 */
export function SkeletonDialog({ onClose }: { onClose: () => void }) {
  const [choices, setChoices] = useState<Record<string, string>>({});
  const [plan, setPlan] = useState<SkeletonPlan | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    setPlan(null);
    void api.skeletonPlan(choices).then(setPlan).catch(error => notify(messageOf(error)));
  }, [choices]);

  const write = async () => {
    setBusy(true);

    try {
      const done = await api.skeletonApply(choices);

      notify(`Skeleton ids written to ${done.written} files (${done.already} already had theirs).${done.failed.length ? ` ${done.failed.length} failed: ${done.failed[0]}` : ''}`, done.failed.length === 0);
      setChoices({ ...choices });
    } catch (error) {
      notify(messageOf(error));
    } finally {
      setBusy(false);
    }
  };

  const models = plan?.assignments.filter(a => a.kind === 'model') ?? [];
  const pending = plan?.assignments.filter(a => a.current !== a.id).length ?? 0;

  return (
    <Dialog title="Skeleton ids" onClose={onClose}>
      <p class="muted" style="margin:0 0 8px">
        Each model and each animation file made for it carries the id of its rig. Girls on one id share a skeleton. A girl who is not built on one of the game's skeletons has one of the
        pack's own: type an id such as <code>mypack:dragon</code> next to her (the same id for girls who share it). A skeleton of the pack's own is kept when the ids are written again.
      </p>
      <datalist id="skeleton-ids">{(plan?.groups ?? []).map(group => <option key={group.id} value={group.id} />)}</datalist>
      {!plan && <p class="muted">Looking at the pack...</p>}
      {plan && (
        <div style="max-height:50vh;overflow:auto">
          {plan.groups.map(group => (
            <div class="imp-card" key={group.id} style="margin-bottom:8px">
              <strong>{group.id}</strong> <span class="muted">{group.preset ? "the game's skeleton" : "this pack's own skeleton"} · {group.models.length} models, {group.animations} animation files</span>
              <div style="display:flex;flex-wrap:wrap;gap:6px;margin-top:6px">
                {models.filter(m => m.id === group.id).map(m => (
                  <label key={m.rel} style="display:flex;gap:4px;align-items:center">
                    {m.character}
                    <input
                      class="input"
                      value={choices[m.character] ?? ''}
                      placeholder={group.id}
                      list="skeleton-ids"
                      style="width:190px"
                      onChange={event => {
                        const value = (event.currentTarget as HTMLInputElement).value.trim();

                        setChoices(value ? { ...choices, [m.character]: value } : Object.fromEntries(Object.entries(choices).filter(([k]) => k !== m.character)));
                      }}
                    />
                  </label>
                ))}
              </div>
            </div>
          ))}
          {plan.rejected.map(message => <p class="inline-problem" key={message}>{message}</p>)}
          {plan.unreadable.length > 0 && <p class="muted">Left out, could not be read: {plan.unreadable.join('; ')}</p>}
        </div>
      )}
      <div class="foot">
        <button class="btn ghost" onClick={onClose}>Close</button>
        <button class="btn primary" disabled={busy || !plan || pending === 0} onClick={() => void write()}>
          {pending === 0 ? 'All ids are in place' : `Write ids to ${pending} files`}
        </button>
      </div>
    </Dialog>
  );
}
