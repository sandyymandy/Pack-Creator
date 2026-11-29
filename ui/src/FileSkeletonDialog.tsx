import { useEffect, useState } from 'preact/hooks';
import { api } from './api';
import { Dialog } from './Dialogs';
import { messageOf, notify } from './notify';
import type { FileSkeleton } from './types';

const nameOf = (rel: string) => rel.slice(rel.lastIndexOf('/') + 1);

/**
 * The skeleton id of one model or animation file, and a way to change it: the id it has now, one to type or pick (the game's skeletons and the ones the pack already uses are
 * listed), and, when the file belongs to a girl, whether her other models and animation files take the new id too so she stays one rig. A copy of every file as it was is kept.
 */
export function FileSkeletonDialog({ rel, onClose, onDone }: { rel: string; onClose: () => void; onDone: () => void }) {
  const [info, setInfo] = useState<FileSkeleton | null>(null);
  const [id, setId] = useState('');
  const [withOthers, setWithOthers] = useState(true);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    void api.skeletonFile(rel).then(found => { setInfo(found); setId(found.current ?? ''); }).catch(error => { notify(messageOf(error)); onClose(); });
  }, [rel]);

  const typed = id.trim();
  const valid = /^[a-z0-9_.-]+:[a-z0-9_./-]+$/.test(typed);
  const same = !!info && typed === (info.current ?? '');

  const apply = async () => {
    setBusy(true);

    try {
      const done = await api.skeletonSetFile(rel, typed, withOthers && (info?.others ?? 0) > 0);

      if (done.failed.length > 0) notify(`Not all files could be changed: ${done.failed[0]}`);
      else notify(`The skeleton id is ${typed} in ${done.written} file${done.written === 1 ? '' : 's'}.`, true);

      onDone();
      onClose();
    } catch (error) {
      notify(messageOf(error));
      setBusy(false);
    }
  };

  return (
    <Dialog title={`Skeleton id of ${nameOf(rel)}`} onClose={onClose}>
      {!info && <p class="muted">Reading the file…</p>}
      {info && (
        <>
          <p class="muted" style="margin-top:0">
            The skeleton id says which rig a {info.kind === 'model' ? 'model' : 'set of clips'} is made for. The game plays a clip on a model only when their ids are the same, and a scene role is filled by the skeletons its layout lists.
          </p>
          <div class="field">
            <label>Now</label>
            <div>{info.current ? <code>{info.current}</code> : <span class="muted">none: no scene role that names a skeleton can use this file</span>}</div>
          </div>
          <div class="field">
            <label>New id</label>
            <input class={'input' + (typed !== '' && !valid ? ' bad' : '')} autoFocus list="file-skeleton-ids" value={id} placeholder="mypack:dragon" onInput={event => setId((event.target as HTMLInputElement).value)} />
            <datalist id="file-skeleton-ids">{info.known.map(known => <option key={known} value={known} />)}</datalist>
            {typed !== '' && !valid ? <span class="problem">Write it as namespace:name in lower case, such as mypack:dragon.</span> : <span class="hint">The game's skeletons (pleasurehorizons:jenny...) and the ones this pack uses are offered as you type.</span>}
          </div>
          {info.others > 0 && (
            <label class="check-inline">
              <input type="checkbox" checked={withOthers} onChange={event => setWithOthers((event.target as HTMLInputElement).checked)} />
              <span>Give {info.character ? <b>{info.character}</b> : 'her'}'s {info.others} other model and animation file{info.others === 1 ? '' : 's'} the same id <span class="muted">(so she stays one rig)</span></span>
            </label>
          )}
          <div class="foot">
            <button class="btn ghost" onClick={onClose}>Cancel</button>
            <button class="btn primary" disabled={busy || !valid || same} onClick={() => void apply()}>{same ? 'It is already that id' : busy ? 'Writing…' : 'Change the id'}</button>
          </div>
        </>
      )}
    </Dialog>
  );
}
