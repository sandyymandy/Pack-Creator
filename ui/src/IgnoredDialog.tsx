import { useEffect, useState } from 'preact/hooks';
import { api } from './api';
import { Dialog } from './Dialogs';
import { messageOf, notify } from './notify';
import type { IgnoreRule } from './types';

/** The problems set aside on purpose, each with what it covers, and a button to start showing it again. */
export function IgnoredDialog({ onClose, onChanged }: { onClose: () => void; onChanged: () => void }) {
  const [rules, setRules] = useState<IgnoreRule[] | null>(null);

  const load = () => api.ignoredList().then(setRules).catch(error => notify(messageOf(error)));

  useEffect(() => { void load(); }, []);

  const remove = async (index: number) => {
    try {
      await api.ignoreRemove(index);
      await load();
      onChanged();
    } catch (error) {
      notify(messageOf(error));
    }
  };

  const covers = (rule: IgnoreRule) => (rule.message ? 'this problem' : rule.file ? 'every problem of this kind in this file' : 'every problem of this kind');

  return (
    <Dialog title="Ignored problems" onClose={onClose}>
      <p class="muted" style="margin-top:0">These problems are not shown, not counted and not repaired by Fix all. They are kept with the project, so they stay ignored. Show one again with Stop ignoring.</p>
      {!rules && <p class="muted">Reading the list…</p>}
      {rules && rules.length === 0 && <p class="muted">Nothing is ignored.</p>}
      {rules && rules.length > 0 && (
        <div style="max-height:50vh;overflow:auto">
          {rules.map((rule, index) => (
            <div class="imp-card" key={index} style="margin-bottom:8px;display:flex;gap:10px;align-items:flex-start">
              <div style="flex:1;min-width:0">
                <div><code>{rule.code}</code> <span class="muted">{covers(rule)}</span></div>
                {rule.file && <div class="muted" style="overflow:hidden;text-overflow:ellipsis">{rule.file}</div>}
                {rule.message && <div class="muted" style="font-size:12px">{rule.message}</div>}
              </div>
              <button class="btn small" onClick={() => void remove(index)}>Stop ignoring</button>
            </div>
          ))}
        </div>
      )}
      <div class="foot"><button class="btn primary" onClick={onClose}>Close</button></div>
    </Dialog>
  );
}
