import { useEffect, useRef, useState } from 'preact/hooks';
import { api } from '../api';
import { BlockbenchDialog } from '../BlockbenchDialog';
import { Dialog } from '../Dialogs';
import { messageOf, notify } from '../notify';
import type { ModelData, ClipData, ViewerFiles } from '../types';
import { ClipManager } from '../ClipManager';
import { CueEditor } from './CueEditor';
import { PhysicsPanel } from './PhysicsPanel';
import { createViewer, type Shading, type Smoothing, type Viewer as Scene } from './scene';

const nameOf = (rel: string) => rel.slice(rel.lastIndexOf('/') + 1);
const SPEEDS = [0.25, 0.5, 1, 2];

const SLOT_ORDER = ['head', 'chest', 'legs', 'feet'];
const slotOf = (file: string) => (file.split('/').pop() ?? '').replace('.strutmodel', '');

/** The 3D view of a model or an animation of a girl in the pack: her model, her texture, and any clip of hers played on it with its cues. */
/** Stands for the base mod's male model in the viewer (it is the program's own, not a file of the pack). */
const MALE_MODEL = 'bundled:male';

/** What an animation file is called in the list: where it is (a scene's role, the everyday clips) and its name, since many are called the same in different folders. */
function animationLabel(rel: string): string {
  const scene = rel.match(/\/animations\/scenes\/([^/]+)\/([^/]+)\/(?:skeletons|characters)\/([^/]+)\.strutanim$/);

  if (scene) return `${scene[1]} · ${scene[2]} · ${scene[3]}`;

  const base = rel.match(/\/animations\/(?:base|entities\/girls)\/(?:(?:skeletons|characters)\/)?([^/]+)\.strutanim$/);

  return base ? `everyday · ${base[1]}` : nameOf(rel);
}

/** What each file's viewer was showing when it was left (the tabs are switched, so a viewer is made again each time): the clip, where the timeline was, the speed and the choices of girl,
 *  model and animation file. It is put back when the file is shown again, so two animations can be compared by switching between them. */
interface Remembered { clip: string; time: number; speed: number; animation: string | null; model: string | null; girlId: string | null }
const remembered = new Map<string, Remembered>();

export function Viewer({ rel }: { rel: string }) {
  const host = useRef<HTMLDivElement>(null);
  const scene = useRef<Scene | null>(null);
  const saved = useRef(remembered.get(rel)).current;
  /* The time to go back to once the clip and the model are both there. */
  const pendingTime = useRef<number | null>(saved ? saved.time : null);
  const modelReady = useRef(false);
  const [files, setFiles] = useState<ViewerFiles | null>(null);
  const [model, setModel] = useState<string | null>(null);
  /* The girls a skeleton's clips can be shown on, and the one chosen. */
  const [girls, setGirls] = useState<NonNullable<ViewerFiles['girls']>>([]);
  const [girlId, setGirlId] = useState<string | null>(null);
  const [animation, setAnimation] = useState<string | null>(null);
  const [clips, setClips] = useState<ClipData[]>([]);
  const [clipName, setClipName] = useState(saved?.clip ?? '');
  const [playing, setPlaying] = useState(false);
  const [time, setTime] = useState(0);
  const [speed, setSpeed] = useState(saved?.speed ?? 1);
  const [rigHidden, setRigHidden] = useState(true);
  const [shading, setShading] = useState<Shading>('lit');
  const [brightness, setBrightness] = useState(1);
  const [smoothing, setSmoothing] = useState<Smoothing>('authored');
  const [grid, setGrid] = useState(true);
  const [problem, setProblem] = useState<string | null>(null);
  const [info, setInfo] = useState('');
  const [editingCues, setEditingCues] = useState(false);
  const [blockbenchDialog, setBlockbenchDialog] = useState(false);
  const [pickModel, setPickModel] = useState<string | null>(null);
  const [opening, setOpening] = useState(false);
  const [reload, setReload] = useState(0);
  const [managing, setManaging] = useState(false);
  /* Which of the panels over the bars is open: View, Cues or Physics (one at a time). */
  const [pop, setPop] = useState<'view' | 'cues' | 'physics' | null>(null);
  const viewOpen = pop === 'view';
  const setViewOpen = (value: boolean | ((open: boolean) => boolean)) => setPop(previous => ((typeof value === 'function' ? value(previous === 'view') : value) ? 'view' : null));
  /* Which slots of her armour are worn in the preview. */
  const [worn, setWorn] = useState<Set<string>>(new Set());

  const isModel = rel.endsWith('.strutmodel');
  /* The male's clips of a scene (male/skeletons/male.strutanim, male/characters/<girl>.strutanim) are for the base mod's male, whose model the Pack Creator has: they are shown on him,
     whatever girl the file is named for, with the player's skin. */
  const isMale = !isModel && (/\/animations\/scenes\/[^/]+\/male\//.test(rel) || /\/male\.strutanim$/.test(rel));
  const clip = clips.find(c => c.name === clipName) ?? null;
  /* A model can finish loading after the clips do, so it is given the clip as it is then, not as it was when the load started. */
  const latestClip = useRef<ClipData | null>(null);

  latestClip.current = clip;

  /* What is shown now, kept for when this file is left. */
  const snapshot = useRef<Remembered>({ clip: clipName, time, speed, animation, model, girlId });

  snapshot.current = { clip: clipName, time, speed, animation, model, girlId };

  /* Goes back to where the timeline was, once there is a clip on a loaded model to put it on. */
  const restoreTime = () => {
    const at = pendingTime.current;

    if (at === null || !modelReady.current || !latestClip.current) return;

    pendingTime.current = null;
    scene.current?.pause();
    scene.current?.seek(at);
    setTime(at);
  };

  /* The scene is made once; what it shows follows the choices below. */
  useEffect(() => {
    const created = createViewer(host.current!);

    created.onTick((t, p) => { setTime(t); setPlaying(p); });
    scene.current = created;

    return () => {
      /* A file that was never shown (its clips not read) keeps what it had. */
      if (snapshot.current.clip !== '' || !remembered.has(rel)) remembered.set(rel, snapshot.current);

      created.dispose();
      scene.current = null;
    };
  }, []);

  /* The girl's files. */
  useEffect(() => {
    let current = true;

    void api.viewerFiles(rel).then(found => {
      if (!current) return;

      /* A skeleton's clips are shown on the first girl who is on that skeleton (the one to show them on is chosen at the top). */
      const first = found.girls?.find(g => g.id === saved?.girlId) ?? found.girls?.[0];

      setFiles(first ? { ...found, models: first.models, texture: first.texture, id: first.id } : found);

      const models = first ? first.models : found.models;

      setModel(isModel ? rel : isMale ? MALE_MODEL : saved?.model && models.includes(saved.model) ? saved.model : models[0] ?? null);
      setGirlId(first?.id ?? null);
      setGirls(found.girls ?? []);

      const base = found.animations.find(a => nameOf(a) === `base.${found.id}.strutanim`);

      setAnimation(isModel ? (saved?.animation && found.animations.includes(saved.animation) ? saved.animation : base ?? found.animations[0] ?? null) : rel);
    }).catch(error => setProblem(messageOf(error)));

    return () => { current = false; };
  }, [rel]);

  /* Coming back from Blockbench, where the model, animation or texture may have been saved: read them again. */
  const watched = [model, animation, files?.texture].filter((f): f is string => !!f && f !== MALE_MODEL);
  const lastStamps = useRef('');

  useEffect(() => {
    let current = true;

    void api.stamps(watched).then(list => { if (current) lastStamps.current = JSON.stringify(list); }).catch(() => undefined);

    return () => { current = false; };
  }, [model, animation, files, reload]);

  useEffect(() => {
    const check = () => {
      void api.stamps(watched).then(list => {
        const now = JSON.stringify(list);

        if (lastStamps.current && now !== lastStamps.current) setReload(n => n + 1);
      }).catch(() => undefined);
    };

    window.addEventListener('focus', check);

    return () => window.removeEventListener('focus', check);
  }, [model, animation, files]);

  /* The armour worn in the preview: each worn slot's model, on the pack's armour texture or the game's. */
  useEffect(() => {
    if (!files) return;

    let current = true;

    void (async () => {
      const pieces: { model: ModelData; texture: string | null }[] = [];
      const texture = files.armourTexture ? await api.readImage(files.armourTexture).catch(() => null) : await api.bundledArmourTexture().catch(() => null);

      for (const file of files.armour.filter(f => worn.has(slotOf(f)))) {
        try {
          pieces.push({ model: await api.readModel(file), texture });
        } catch (error) {
          notify(messageOf(error));
        }
      }

      if (current) scene.current?.setArmour(pieces);
    })();

    return () => { current = false; };
  }, [files, worn, reload]);

  /* The model and its texture. */
  useEffect(() => {
    if (!model || !files) return;

    let current = true;

    void (async () => {
      try {
        const data = model === MALE_MODEL ? await api.bundledMale() : await api.readModel(model);
        const texture = model === MALE_MODEL ? '/player_skin.png' : files.texture ? await api.readImage(files.texture).catch(() => null) : model.includes('/strut/models/armour/') ? await api.bundledArmourTexture().catch(() => null) : null;

        if (texture) await scene.current?.preloadTexture(texture).catch(() => undefined);

        if (!current) return;

        scene.current?.loadModel(data, texture);
        scene.current?.setClip(latestClip.current);
        modelReady.current = true;
        restoreTime();
        setInfo(`${data.groupBones.length} bones, ${data.cubes.length} cubes${data.meshes.length ? `, ${data.meshes.length} meshes` : ''}${data.extensions.length ? ', physics' : ''}${data.skeletonId ? `, skeleton ${data.skeletonId}` : ', no skeleton id'}`);
        setProblem(null);
      } catch (error) {
        if (current) setProblem(messageOf(error));
      }
    })();

    return () => { current = false; };
  }, [model, files, reload]);

  /* The clips of the chosen animation file. */
  useEffect(() => {
    /* No file yet (it is found a moment after the viewer opens): the clip that was remembered stays, and is looked for when the file's clips are read. */
    if (!animation) {
      setClips([]);
      return;
    }

    let current = true;

    void api.readAnimation(animation).then(list => {
      if (!current) return;

      setClips(list);
      setClipName(previous => (list.some(c => c.name === previous) ? previous : list[0]?.name ?? ''));
    }).catch(error => notify(messageOf(error)));

    return () => { current = false; };
  }, [animation, reload]);

  useEffect(() => {
    scene.current?.setClip(clip);
    setTime(0);
    setPlaying(false);
    restoreTime();
  }, [clipName, clips]);

  useEffect(() => { scene.current?.setSpeed(speed); }, [speed]);
  /* An armour model is all armour bones, which count as the scene rig: show them for it. */
  useEffect(() => { if (model) setRigHidden(!model.includes('/strut/models/armour/')); }, [model]);
  useEffect(() => { scene.current?.setRigHidden(rigHidden); }, [rigHidden]);
  useEffect(() => { scene.current?.setShading(shading); }, [shading]);
  useEffect(() => { scene.current?.setBrightness(brightness); }, [brightness]);
  useEffect(() => { scene.current?.setSmoothing(smoothing); }, [smoothing]);
  useEffect(() => { scene.current?.setGrid(grid); }, [grid]);

  const expressions = clip ? clip.channels.reduce((n, c) => n + c.keys.filter(k => k.value.expressions.some(e => e !== null)).length, 0) : 0;
  const duration = clip?.duration ?? 0;

  const toggle = () => {
    const now = scene.current?.isPlaying() ?? false;

    if (now) scene.current?.pause();
    else scene.current?.play();

    setPlaying(scene.current?.isPlaying() ?? false);
  };

  /* Opens the model in Blockbench with her texture; an animation file is opened on a model the person picks. */
  const openInBlockbench = async (modelFile: string, animationFile: string | null) => {
    setOpening(true);

    try {
      const status = await api.blockbenchStatus();

      if (!status.exe || !status.versionOk) {
        setBlockbenchDialog(true);
        return;
      }

      await api.openInBlockbench(modelFile, files?.texture ?? null, animationFile);
    } catch (error) {
      notify(messageOf(error));
    } finally {
      setOpening(false);
    }
  };

  const editInBlockbench = () => {
    if (isModel) {
      void openInBlockbench(rel, null);
    } else if (/\/animations\/scenes\/[^/]+\/male\//.test(rel) || /\/male\.strutanim$/.test(rel)) {
      /* The male's clips go on the base mod's male model, which the Pack Creator has. */
      void openInBlockbench('bundled:male', rel);
    } else if (files && files.models.length === 1) {
      void openInBlockbench(files.models[0], rel);
    } else if (files && files.models.length > 1) {
      setPickModel(model ?? files.models[0]);
    } else {
      notify('There is no model of hers in this pack to put the animation on. Add or import her model first.');
    }
  };

  return (
    <div class="viewer">
      <div class="viewer-bar">
        {girls.length > 0 && (
          <select class="input small-select" title="The clips of a skeleton are for every girl on it: choose one to see them on" value={girlId ?? ''} onChange={e => {
            const chosen = girls.find(g => g.id === (e.target as HTMLSelectElement).value);

            if (!chosen || !files) return;

            setGirlId(chosen.id);
            setFiles({ ...files, models: chosen.models, texture: chosen.texture, id: chosen.id });
            setModel(chosen.models.find(m => m.includes('/nude/')) ?? chosen.models[0] ?? null);
          }}>
            {girls.map(g => <option key={g.id} value={g.id}>{g.id}{g.example ? ' (the game)' : ''}</option>)}
          </select>
        )}
        {files && files.models.length > 1 && !isMale && (
          <select class="input small-select" value={model ?? ''} onChange={e => setModel((e.target as HTMLSelectElement).value)}>
            {files.models.map(m => <option key={m} value={m}>{m.includes('/nude/') ? 'Nude model' : m.includes('/dressed/') ? 'Dressed model' : nameOf(m)}</option>)}
          </select>
        )}
        {/* Which file of animations to play is chosen only on a model, which has several; an animation file is the one it was opened on. */}
        {isModel && files && files.animations.length > 1 && (
          <select class="input small-select" title="The file whose clips are played on this model" value={animation ?? ''} onChange={e => setAnimation((e.target as HTMLSelectElement).value)}>
            {files.animations.map(a => <option key={a} value={a}>{animationLabel(a)}</option>)}
          </select>
        )}
        {clips.length > 0 && (
          <select class="input small-select" value={clipName} onChange={e => setClipName((e.target as HTMLSelectElement).value)}>
            {clips.map(c => <option key={c.name} value={c.name}>{c.name.replace(/^animation\./, '')}</option>)}
          </select>
        )}
        <button class="btn small" disabled={opening} title={isModel ? 'Open this model and her texture in Blockbench' : 'Open this animation in Blockbench, on a model you choose'} onClick={editInBlockbench}>{opening ? 'Opening...' : 'Edit in Blockbench'}</button>
        {!isModel && animation && clips.length > 0 && <button class="btn small" title="See every animation in this file and remove the ones you do not want" onClick={() => setManaging(true)}>Animations…</button>}
        <span class="grow" />
        <span class="muted viewer-info">{info}</span>
        <div class="view-menu">
          <button class={'btn small' + (viewOpen ? ' on' : '')} title="How the model is drawn, the armour it wears, the grid and the scene rig" onClick={() => setViewOpen(open => !open)}>View ▾</button>
          {viewOpen && (
            <>
              <div class="view-backdrop" onClick={() => setViewOpen(false)} />
              <div class="view-panel">
                <label class="view-row"><span>Shading</span>
                  <select class="input small-select" value={shading} onChange={e => setShading((e.target as HTMLSelectElement).value as Shading)}>
                    <option value="lit">Lit</option>
                    <option value="flat">Flat (texture only)</option>
                    <option value="normals">Normals</option>
                    <option value="wire">Wireframe</option>
                  </select>
                </label>
                <label class="view-row"><span>Smoothing</span>
                  <select class="input small-select" value={smoothing} onChange={e => setSmoothing((e.target as HTMLSelectElement).value as Smoothing)}>
                    <option value="authored">As authored</option>
                    <option value="smooth">All meshes</option>
                    <option value="flat">Off</option>
                  </select>
                </label>
                <label class="view-row"><span>Brightness</span><input type="range" class="bright" min={0.2} max={2} step={0.05} value={brightness} onInput={e => setBrightness(Number((e.target as HTMLInputElement).value))} /></label>
                <label class="view-row check-inline"><input type="checkbox" checked={grid} onChange={e => setGrid((e.target as HTMLInputElement).checked)} /> Grid</label>
                <label class="view-row check-inline" title="The scene rig: the male's body, items, armour and cameras"><input type="checkbox" checked={!rigHidden} onChange={e => setRigHidden(!(e.target as HTMLInputElement).checked)} /> Scene rig</label>
                {files && files.armour.length > 0 && isModel && (
                  <div class="view-group">
                    <span class="muted">Armour worn</span>
                    {files.armour.map(file => slotOf(file)).sort((x, y) => SLOT_ORDER.indexOf(x) - SLOT_ORDER.indexOf(y)).map(slot => (
                      <label key={slot} class="view-row check-inline"><input type="checkbox" checked={worn.has(slot)} onChange={e => setWorn(previous => { const next = new Set(previous); if ((e.target as HTMLInputElement).checked) next.add(slot); else next.delete(slot); return next; })} /> {slot}</label>
                    ))}
                  </div>
                )}
              </div>
            </>
          )}
        </div>
      </div>

      <div class="viewer-canvas" ref={host} />

      {problem && <div class="viewer-problem">{problem}</div>}

      {clip && editingCues && animation && (
        <CueEditor
          rel={animation}
          clip={clip}
          time={time}
          onSeek={t => { scene.current?.pause(); setPlaying(false); scene.current?.seek(t); setTime(t); }}
          onSaved={list => setClips(previous => previous.map(c => list.find(n => n.name === c.name) ?? c))}
          onDone={() => setEditingCues(false)}
        />
      )}

      <div class="viewer-controls">
        <button class="btn small" disabled={!clip} onClick={toggle}>{playing ? 'Pause' : 'Play'}</button>
        <input
          type="range"
          class="scrub"
          min={0}
          max={duration || 1}
          step={0.001}
          value={time}
          disabled={!clip}
          onInput={e => { const t = Number((e.target as HTMLInputElement).value); scene.current?.pause(); setPlaying(false); scene.current?.seek(t); setTime(t); }}
        />
        <span class="muted time">{time.toFixed(2)} / {duration.toFixed(2)} s</span>
        <select class="input small-select" value={speed} onChange={e => setSpeed(Number((e.target as HTMLSelectElement).value))}>
          {SPEEDS.map(s => <option key={s} value={s}>{s}x</option>)}
        </select>
        <label class="check-inline"><input type="checkbox" checked={clip ? clip.loopMode !== 0 : true} onChange={e => scene.current?.setLoop((e.target as HTMLInputElement).checked)} /> Loop</label>

        {clip && animation && (
          <div class="view-menu">
            <button class={'btn small' + (pop === 'cues' ? ' on' : '')} title="The sounds and effects this clip fires, and where" onClick={() => setPop(open => (open === 'cues' ? null : 'cues'))}>Cues{clip.events.length > 0 ? ` (${clip.events.length})` : ''} ▴</button>
            {pop === 'cues' && (
              <>
                <div class="view-backdrop" onClick={() => setPop(null)} />
                <div class="view-panel up wide">
                  {clip.events.length === 0 && <span class="muted">No cues in this clip.</span>}
                  {clip.events.length > 0 && (
                    <div class="pop-cues">
                      {clip.events.map((event, index) => (
                        <button key={index} class={'cue ' + event.kind + (Math.abs(event.time - time) < 0.04 ? ' now' : '')} title={`${event.kind} at ${event.time.toFixed(2)} s`} onClick={() => { scene.current?.pause(); setPlaying(false); scene.current?.seek(event.time); setTime(event.time); }}>
                          <span class="when">{event.time.toFixed(2)}</span> {event.payload.replace(/\u001f/g, ' · ')}
                        </button>
                      ))}
                    </div>
                  )}
                  <div class="view-group"><button class="btn small" onClick={() => { setPop(null); setEditingCues(true); }}>{clip.events.length > 0 ? 'Edit cues…' : 'Add cues…'}</button></div>
                </div>
              </>
            )}
          </div>
        )}

        {model && (
          <div class="view-menu">
            <button class={'btn small' + (pop === 'physics' ? ' on' : '')} title="The soft bodies the model has, and trying them out" onClick={() => setPop(open => (open === 'physics' ? null : 'physics'))}>Physics ▴</button>
            {/* The panel stays in the page when closed: what it is simulating goes on running. */}
            <div class="view-backdrop" style={{ display: pop === 'physics' ? 'block' : 'none' }} onClick={() => setPop(null)} />
            <div class="view-panel up wide" style={{ display: pop === 'physics' ? 'flex' : 'none' }}>
              <PhysicsPanel model={model} reload={reload} scene={scene} />
            </div>
          </div>
        )}
      </div>

      {managing && animation && <ClipManager rel={animation} clips={clips} onClose={() => setManaging(false)} onDeleted={() => { setManaging(false); setReload(count => count + 1); }} />}

      {blockbenchDialog && <BlockbenchDialog onClose={() => setBlockbenchDialog(false)} />}

      {pickModel && files && (
        <Dialog title="Edit the animation on which model?" onClose={() => setPickModel(null)}>
          <p class="muted" style="margin:0 0 8px">Blockbench needs her model to show the animation on.</p>
          <div style="display:flex;flex-direction:column;gap:6px">
            {files.models.map(m => (
              <label key={m} class="check-inline"><input type="radio" name="bbmodel" checked={pickModel === m} onChange={() => setPickModel(m)} /> {m.includes('/nude/') ? 'Nude model' : m.includes('/dressed/') ? 'Dressed model' : nameOf(m)} <span class="muted">{m}</span></label>
            ))}
          </div>
          <div class="foot">
            <button class="btn ghost" onClick={() => setPickModel(null)}>Cancel</button>
            <button class="btn primary" onClick={() => { const chosen = pickModel; setPickModel(null); void openInBlockbench(chosen, rel); }}>Open in Blockbench</button>
          </div>
        </Dialog>
      )}

      {expressions > 0 && <div class="viewer-note">{expressions} keyframes use Molang expressions. The viewer works them out (query.anim_time and math.*; a query it does not know counts as 0), so check one in the game if it matters.</div>}
    </div>
  );
}
