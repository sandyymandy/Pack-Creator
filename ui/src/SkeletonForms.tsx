import { useEffect, useState } from 'preact/hooks';
import { api } from './api';
import { Labeled } from './GirlForm';
import type { Reference } from './types';

/*
 * The skeleton and part editors: a skeleton file (data/<namespace>/skeletons/<id>.json) and a part file
 * (data/<namespace>/skeleton_parts/<skeleton>/<slot>/<part>.json) as forms. Each writes only what differs from the game's defaults, and keeps
 * anything it does not show as it is.
 */

type Json = Record<string, unknown>;

const isObject = (value: unknown): value is Json => typeof value === 'object' && value !== null && !Array.isArray(value);
const strings = (value: unknown): string[] => Array.isArray(value) ? value.map(String) : [];
const LAYERS: { id: string; label: string; hint: string }[] = [
  { id: 'main', label: 'Main', hint: 'tinted by the main colour' },
  { id: 'highlight', label: 'Highlight', hint: 'tinted by the highlight' },
  { id: 'accent', label: 'Accent', hint: 'tinted by the accent' },
  { id: 'detail', label: 'Detail', hint: 'drawn as painted' }
];
/** The slots the game treats as clothing when a skeleton does not say. */
const CLOTHING_NAMES = ['underwear', 'bottom', 'top', 'shoes', 'headwear', 'facewear', 'accessory'];

/** A file the form cannot read, with the way back to it. */
function NotJson({ onShowJson }: { onShowJson: () => void }) {
  return (
    <div class="form-pane">
      <div class="form-note">
        This file is not valid JSON right now, or is not an object, so the form cannot read it. Fix it in the JSON view, and the form comes back.
        <div style="margin-top:10px"><button class="btn" onClick={onShowJson}>Show the JSON</button></div>
      </div>
    </div>
  );
}

function parse(text: string): Json | null {
  try {
    const parsed: unknown = JSON.parse(text);

    return isObject(parsed) ? parsed : null;
  } catch {
    return null;
  }
}

/** A copy of `file` with `key` set, or taken out when the value is empty (or the default). */
function put(file: Json, key: string, value: unknown, empty?: unknown): Json {
  const out = { ...file };
  const blank = value === undefined || value === '' || (Array.isArray(value) && value.length === 0) || (isObject(value) && Object.keys(value).length === 0) || value === empty;

  if (blank) delete out[key];
  else out[key] = value;

  return out;
}

/** Words added one at a time and taken away with their ✕. */
function Chips({ values, onChange, suggestions, placeholder, listId }: { values: string[]; onChange: (values: string[]) => void; suggestions?: string[]; placeholder: string; listId: string }) {
  const [adding, setAdding] = useState('');
  const add = () => {
    const value = adding.trim();

    if (value && !values.includes(value)) onChange([...values, value]);
    setAdding('');
  };

  return (
    <>
      <div class="tagrow">
        {values.map(value => <button key={value} class="tag on" title="Remove" onClick={() => onChange(values.filter(each => each !== value))}>{value} ✕</button>)}
      </div>
      {suggestions && <datalist id={listId}>{suggestions.map(each => <option key={each} value={each} />)}</datalist>}
      <div class="row">
        <input class="input grow" list={suggestions ? listId : undefined} placeholder={placeholder} value={adding}
          onInput={event => setAdding((event.target as HTMLInputElement).value)} onKeyDown={event => { if (event.key === 'Enter') add(); }} />
        <button class="btn" onClick={add}>Add</button>
      </div>
    </>
  );
}

/** A set of texture layers: main, highlight and accent tinted by her colour set, detail drawn as painted. */
function Layers({ value, onChange, idPrefix }: { value: unknown; onChange: (value: Json) => void; idPrefix: string }) {
  const layers = isObject(value) ? value : {};

  return (
    <div class="form-grid">
      {LAYERS.map(layer => (
        <Labeled key={layer.id} label={layer.label} hint={layer.hint}>
          <input class="input" id={idPrefix + layer.id} value={String(layers[layer.id] ?? '')} placeholder="namespace:textures/....png"
            onInput={event => onChange(put(layers, layer.id, (event.target as HTMLInputElement).value.trim()))} />
        </Labeled>
      ))}
    </div>
  );
}

/** Texture sets on the same model, one picked for each girl by weight. */
function Variants({ value, onChange, what }: { value: unknown; onChange: (value: Json[]) => void; what: string }) {
  const variants = Array.isArray(value) ? value.filter(isObject) : [];
  const set = (index: number, next: Json) => onChange(variants.map((each, at) => at === index ? next : each));

  return (
    <>
      {variants.map((variant, index) => (
        <div class="form-grid nested" key={index}>
          <Labeled label="Id">
            <input class="input" value={String(variant.id ?? '')} onInput={event => set(index, { ...variant, id: (event.target as HTMLInputElement).value.trim() })} />
          </Labeled>
          <Labeled label="Weight" hint="Twice the weight, twice as likely">
            <input class="input" type="number" min={1} max={10000} value={Number(variant.weight ?? 1)}
              onInput={event => set(index, put(variant, 'weight', Number((event.target as HTMLInputElement).value), 1))} />
          </Labeled>
          <div style="grid-column:1/-1">
            <Layers value={variant.layers} idPrefix={`variant-${index}-`} onChange={layers => set(index, { ...variant, layers })} />
            <button class="btn ghost small" onClick={() => onChange(variants.filter((_, at) => at !== index))}>Remove this {what}</button>
          </div>
        </div>
      ))}
      <button class="btn ghost small" onClick={() => { let n = variants.length + 1; while (variants.some(each => each.id === `variant_${n}`)) n++; onChange([...variants, { id: `variant_${n}`, layers: {} }]); }}>Add a {what}</button>
    </>
  );
}

/** Body numbers with a lowest and highest value each (`"height": [0.95, 1.05]`). */
function Ranges({ value, onChange, names, empty }: { value: unknown; onChange: (value: Json) => void; names: string[]; empty: string }) {
  const ranges = isObject(value) ? value : {};
  const [adding, setAdding] = useState('');
  const pair = (name: string): [number, number] => { const each = ranges[name]; return Array.isArray(each) && each.length === 2 ? [Number(each[0]), Number(each[1])] : [1, 1]; };
  const set = (name: string, at: 0 | 1, number: number) => { const next = pair(name); next[at] = number; onChange({ ...ranges, [name]: next }); };
  const add = () => { const name = adding.trim(); if (name && !(name in ranges)) onChange({ ...ranges, [name]: [1, 1] }); setAdding(''); };

  return (
    <>
      {Object.keys(ranges).length === 0 && <div class="hint">{empty}</div>}
      {Object.keys(ranges).map(name => (
        <div class="row" key={name} style="margin-bottom:6px">
          <span style="width:120px">{name}</span>
          <input class="input" type="number" step={0.05} style="width:90px" value={pair(name)[0]} onInput={event => set(name, 0, Number((event.target as HTMLInputElement).value))} />
          <span class="hint">to</span>
          <input class="input" type="number" step={0.05} style="width:90px" value={pair(name)[1]} onInput={event => set(name, 1, Number((event.target as HTMLInputElement).value))} />
          <button class="btn ghost small" onClick={() => { const next = { ...ranges }; delete next[name]; onChange(next); }}>Remove</button>
        </div>
      ))}
      <datalist id="body-numbers">{names.map(each => <option key={each} value={each} />)}</datalist>
      <div class="row">
        <input class="input" list="body-numbers" placeholder="A body number" value={adding} onInput={event => setAdding((event.target as HTMLInputElement).value)} onKeyDown={event => { if (event.key === 'Enter') add(); }} />
        <button class="btn ghost small" onClick={add}>Add a range</button>
      </div>
    </>
  );
}

// What a part's skeleton has

interface SkeletonFacts {
  id: string;
  slots: string[];
  clothing: string[];
  colours: string[];
  body: string[];
  /** Whether it is the pack's own file rather than one of the game's. */
  own: boolean;
}

/** The slots, colour groups and body numbers of the skeleton a part is made for: the pack's own file, else the game's. */
function useSkeleton(namespace: string, name: string, reference: Reference): SkeletonFacts | null {
  const [facts, setFacts] = useState<SkeletonFacts | null>(null);

  useEffect(() => {
    let current = true;
    const game = reference.skeletons?.[`${namespace}:${name}`] ?? reference.skeletons?.[`pleasurehorizons:${name}`];
    const gameId = reference.skeletons?.[`${namespace}:${name}`] ? `${namespace}:${name}` : `pleasurehorizons:${name}`;

    void (async () => {
      const content = await api.readFile(`data/${namespace}/skeletons/${name}.json`).catch(() => null);
      const file = content?.type === 'text' ? parse(content.text) : null;

      if (!current) return;

      if (file) {
        const slots = Array.isArray(file.slots) ? file.slots.filter(isObject) : [];

        setFacts({
          id: `${namespace}:${name}`,
          slots: slots.map(slot => String(slot.id ?? '')).filter(Boolean),
          clothing: slots.filter(slot => slot.clothing === true || (slot.clothing === undefined && CLOTHING_NAMES.includes(String(slot.id)))).map(slot => String(slot.id)),
          colours: isObject(file.colours) ? Object.keys(file.colours) : [],
          body: isObject(file.body) ? Object.keys(file.body) : [],
          own: true
        });
      } else if (game) {
        setFacts({ id: gameId, slots: game.slots, clothing: game.clothing, colours: game.colours, body: game.body, own: false });
      } else {
        setFacts(null);
      }
    })();

    return () => { current = false; };
  }, [namespace, name, reference]);

  return facts;
}

const title = (id: string) => id ? id.charAt(0).toUpperCase() + id.slice(1).replace(/_/g, ' ') : '';

// The part editor

/**
 * A part file as a form: its model and textures, what it can do, when it is picked, and how it goes with the parts around it (needs, conflicts, fitted models for what it
 * goes over, slots it occupies, slots and bones it hides). Its skeleton and slot are the folders it is in.
 */
export function PartForm({ rel, text, reference, onChange, onShowJson }: { rel: string; text: string; reference: Reference; onChange: (text: string) => void; onShowJson: () => void }) {
  const parts = rel.split('/');
  const namespace = parts[1] ?? '';
  const skeletonName = parts[3] ?? '';
  const slot = parts[4] ?? '';
  const partName = (parts[5] ?? '').replace(/\.json$/, '');
  const skeleton = useSkeleton(namespace, skeletonName, reference);
  const root = parse(text);

  if (!root) return <NotJson onShowJson={onShowJson} />;

  const file = root;
  const write = (next: Json) => onChange(JSON.stringify(next, null, 2) + '\n');
  const abilities = isObject(file.abilities) ? file.abilities : {};
  const setAbility = (key: string, value: unknown, empty: unknown) => write(put(file, 'abilities', put(abilities, key, value, empty)));
  const hides = isObject(file.hides) ? file.hides : {};
  const fitted = Array.isArray(file.fitted) ? file.fitted.filter(isObject) : [];
  const setFitted = (list: Json[]) => write(put(file, 'fitted', list));
  const otherSlots = (skeleton?.slots ?? []).filter(each => each !== slot);
  const ruleSuggestions = otherSlots.flatMap(each => [`${each}:*`]);
  const isClothing = skeleton ? skeleton.clothing.includes(slot) : CLOTHING_NAMES.includes(slot);
  const skeletonTitle = title(skeletonName);

  return (
    <div class="form-pane">
      <div class="form-inner">
        <div class="form-card">
          <h3>The part</h3>
          <div class="hint">{skeletonTitle} · {slot}. Its skeleton and slot are the folders it is in; its id is the file name, {namespace}:{partName}.
            {skeleton ? (skeleton.own ? ' The skeleton is this pack\'s own.' : ' The skeleton is one of the game\'s.') : ` No skeleton called ${skeletonName} was found, in this pack or the game.`}</div>
          <Labeled label="Model" hint={fitted.length ? 'Optional with fitted models: without one, it fits only the girls a fitted model is for.' : `Made on the ${skeletonTitle} rig: its bone names, with only this part's geometry kept.`}>
            <input class="input" value={String(file.model ?? '')} placeholder={`${namespace}:strut/models/skeletons/${skeletonName}/${slot}/${partName}.strutmodel`}
              onInput={event => write(put(file, 'model', (event.target as HTMLInputElement).value.trim()))} />
          </Labeled>
        </div>

        <div class="form-card">
          <h3>Textures</h3>
          <div class="hint">One set of layers, or variants: texture sets on the same model, one picked by weight.</div>
          <Labeled label="Layers">
            <Layers value={file.layers} idPrefix="part-" onChange={layers => write(put(file, 'layers', layers))} />
          </Labeled>
          <Labeled label="Variants" hint="Shown as patterns on the customise screen.">
            <Variants value={file.variants} what="variant" onChange={list => write(put(file, 'variants', list))} />
          </Labeled>
        </div>

        <div class="form-card">
          <h3>What it can do</h3>
          <Labeled label="Colour group" hint={skeleton?.colours.length ? `${skeletonTitle}'s groups: ${skeleton.colours.join(', ')}` : 'The group its tinted layers take'}>
            <select class="input" value={String(abilities.colours ?? '')} onChange={event => setAbility('colours', (event.target as HTMLSelectElement).value, '')}>
              <option value="">None: painted in full colour</option>
              {[...new Set([...(skeleton?.colours ?? []), ...(abilities.colours ? [String(abilities.colours)] : [])])].map(group => <option key={group} value={group}>{group}</option>)}
            </select>
          </Labeled>
          <div class="check-list">
            <label class="check"><input type="checkbox" checked={abilities.follows_expressions !== false} onChange={event => setAbility('follows_expressions', (event.target as HTMLInputElement).checked, true)} />
              <span><b>Follows her expressions</b><br /><span class="hint">Hides and shows with her bones. The eyes and mouth need it.</span></span></label>
            <label class="check"><input type="checkbox" checked={abilities.generated !== false} onChange={event => setAbility('generated', (event.target as HTMLInputElement).checked, true)} />
              <span><b>Can be rolled</b><br /><span class="hint">A new girl can be made with it.</span></span></label>
            <label class="check"><input type="checkbox" checked={abilities.customisable !== false} onChange={event => setAbility('customisable', (event.target as HTMLInputElement).checked, true)} />
              <span><b>On the customise screen</b><br /><span class="hint">Players can pick it.</span></span></label>
            <label class="check"><input type="checkbox" disabled={!isClothing && abilities.kept_on !== true} checked={abilities.kept_on === true} onChange={event => setAbility('kept_on', (event.target as HTMLInputElement).checked, false)} />
              <span><b>Kept on when stripped</b><br /><span class="hint">{isClothing ? 'Stays on when she is stripped, as a necklace does.' : 'Only for clothing slots.'}</span></span></label>
          </div>
        </div>

        <div class="form-card">
          <h3>When it is picked</h3>
          <Labeled label="Weight" hint="Twice the weight, twice as likely.">
            <input class="input" type="number" min={1} max={10000} style="width:120px" value={Number(file.weight ?? 1)} onInput={event => write(put(file, 'weight', Number((event.target as HTMLInputElement).value), 1))} />
          </Labeled>
          <Labeled label="Tags" hint="Words other parts' rules name it by, such as long or shape_3.">
            <Chips values={strings(file.tags)} listId="part-tags" placeholder="Add a tag" onChange={list => write(put(file, 'tags', list))} />
          </Labeled>
          <Labeled label="Needs" hint="Each must be on her for this part to be picked: a tag (long), a slot and a tag (breasts:shape_3), or a slot and * for anything in it (headwear:*).">
            <Chips values={strings(file.needs)} listId="part-needs" suggestions={ruleSuggestions} placeholder="slot:tag" onChange={list => write(put(file, 'needs', list))} />
          </Labeled>
          <Labeled label="Conflicts" hint="It is never on her with any of these, and they are never put on with it: the rule works both ways.">
            <Chips values={strings(file.conflicts)} listId="part-conflicts" suggestions={ruleSuggestions} placeholder="slot:tag" onChange={list => write(put(file, 'conflicts', list))} />
          </Labeled>
          <Labeled label="Fits" hint="Body numbers it is made for.">
            <Ranges value={file.fits} names={skeleton?.body ?? []} empty="None: it fits every girl." onChange={ranges => write(put(file, 'fits', ranges))} />
          </Labeled>
        </div>

        <div class="form-card">
          <h3>Over and around other parts</h3>
          <div class="hint">How it goes with what is under it and beside it: a top made for each breast shape, a dress that also fills the bottom, a helmet that hides her hair.</div>
          <Labeled label="Fitted models" hint="The first one whose rules she meets is drawn in place of the model, with its own textures if it has them.">
            {fitted.map((each, index) => (
              <div class="form-grid nested" key={index}>
                <div style="grid-column:1/-1">
                  <Labeled label="When" hint="Rules like needs: breasts:shape_3">
                    <Chips values={strings(each.when)} listId={`fitted-when-${index}`} suggestions={ruleSuggestions} placeholder="slot:tag"
                      onChange={list => setFitted(fitted.map((other, at) => at === index ? { ...other, when: list } : other))} />
                  </Labeled>
                  <Labeled label="Model">
                    <input class="input" value={String(each.model ?? '')} onInput={event => setFitted(fitted.map((other, at) => at === index ? { ...other, model: (event.target as HTMLInputElement).value.trim() } : other))} />
                  </Labeled>
                  <label class="check-inline"><input type="checkbox" checked={isObject(each.layers)}
                    onChange={event => setFitted(fitted.map((other, at) => at === index ? put(other, 'layers', (event.target as HTMLInputElement).checked ? { detail: '' } : undefined) : other))} /> Its own textures</label>
                  {isObject(each.layers) && <Layers value={each.layers} idPrefix={`fitted-${index}-`} onChange={layers => setFitted(fitted.map((other, at) => at === index ? { ...other, layers } : other))} />}
                  <div><button class="btn ghost small" onClick={() => setFitted(fitted.filter((_, at) => at !== index))}>Remove this fitted model</button></div>
                </div>
              </div>
            ))}
            <button class="btn ghost small" onClick={() => setFitted([...fitted, { when: [], model: '' }])}>Add a fitted model</button>
          </Labeled>
          <Labeled label="Occupies" hint="Other slots it fills while it is on: what was picked there is taken off.">
            <Chips values={strings(file.occupies)} listId="part-occupies" suggestions={otherSlots} placeholder="A slot" onChange={list => write(put(file, 'occupies', list))} />
          </Labeled>
          <Labeled label="Hides slots" hint="Slots not drawn while it is drawn. Shown again when it comes off, as when she is stripped.">
            <Chips values={strings(hides.slots)} listId="part-hides-slots" suggestions={otherSlots} placeholder="A slot" onChange={list => write(put(file, 'hides', put(hides, 'slots', list)))} />
          </Labeled>
          <Labeled label="Hides bones" hint="Her own bones not drawn while it is drawn, such as her nipples under a top.">
            <Chips values={strings(hides.bones)} listId="part-hides-bones" placeholder="A bone" onChange={list => write(put(file, 'hides', put(hides, 'bones', list)))} />
          </Labeled>
        </div>
      </div>
    </div>
  );
}

// The skeleton editor

/** A skeleton file as a form: its base model and textures, sex and hitbox, body numbers, slots and colour groups. */
export function SkeletonForm({ rel, text, onChange, onShowJson }: { rel: string; text: string; onChange: (text: string) => void; onShowJson: () => void }) {
  const [group, setGroup] = useState('');
  const [newGroup, setNewGroup] = useState('');
  const root = parse(text);

  if (!root) return <NotJson onShowJson={onShowJson} />;

  const file = root;
  const write = (next: Json) => onChange(JSON.stringify(next, null, 2) + '\n');
  const parts = rel.split('/');
  const namespace = parts[1] ?? '';
  const name = (parts[3] ?? '').replace(/\.json$/, '');
  const slots = Array.isArray(file.slots) ? file.slots.filter(isObject) : [];
  const setSlots = (list: Json[]) => write(put(file, 'slots', list));
  const setSlot = (index: number, next: Json) => setSlots(slots.map((each, at) => at === index ? next : each));
  const move = (index: number, by: number) => {
    const to = index + by;

    if (to < 0 || to >= slots.length) return;

    const list = [...slots];
    const [moved] = list.splice(index, 1);

    list.splice(to, 0, moved);
    setSlots(list);
  };
  const colours = isObject(file.colours) ? file.colours : {};
  const groups = Object.keys(colours);
  const openGroup = groups.includes(group) ? group : groups[0] ?? '';
  const sets = Array.isArray(colours[openGroup]) ? (colours[openGroup] as unknown[]).filter(isObject) : [];
  const setSets = (list: Json[]) => write({ ...file, colours: { ...colours, [openGroup]: list } });
  const setSet = (index: number, next: Json) => setSets(sets.map((each, at) => at === index ? next : each));
  const body = isObject(file.body) ? file.body : {};
  const bodyBones = isObject(file.body_bones) ? file.body_bones : {};
  const sex = String(file.sex ?? 'female');

  return (
    <div class="form-pane">
      <div class="form-inner">
        <div class="form-card">
          <h3>The skeleton</h3>
          <div class="hint">{namespace}:{name}. Its parts go in data/{namespace}/skeleton_parts/{name}/, a folder for each slot.</div>
          <Labeled label="Base model" hint="The rig, nude, without the slots' geometry. Without one it makes no girls.">
            <input class="input" value={String(file.model ?? '')} placeholder={`${namespace}:strut/models/skeletons/${name}/base.strutmodel`} onInput={event => write(put(file, 'model', (event.target as HTMLInputElement).value.trim()))} />
          </Labeled>
          <div class="form-grid">
            <Labeled label="Sex">
              <div class="row">
                <button class={'seg' + (sex === 'female' ? ' on' : '')} onClick={() => write(put(file, 'sex', undefined))}>Female</button>
                <button class={'seg' + (sex === 'male' ? ' on' : '')} onClick={() => write(put(file, 'sex', 'male'))}>Male</button>
              </div>
            </Labeled>
            <Labeled label="Hitbox height" hint="In blocks, before her height number scales it.">
              <input class="input" type="number" min={0.3} max={5} step={0.05} value={Number(file.hitbox_height ?? 1.65)} onInput={event => write(put(file, 'hitbox_height', Number((event.target as HTMLInputElement).value), 1.65))} />
            </Labeled>
          </div>
        </div>

        <div class="form-card">
          <h3>Base textures</h3>
          <Labeled label="Tinted by" hint="The colour group the base's tinted layers take, usually skin.">
            <select class="input" value={String(file.base_colours ?? '')} onChange={event => write(put(file, 'base_colours', (event.target as HTMLSelectElement).value))}>
              <option value="">None</option>
              {[...new Set([...groups, ...(file.base_colours ? [String(file.base_colours)] : [])])].map(each => <option key={each} value={each}>{each}</option>)}
            </select>
          </Labeled>
          <Labeled label="Layers" hint="One set of layers, or base variants below (freckles, tan lines), never both.">
            <Layers value={file.base_layers} idPrefix="base-" onChange={layers => write(put(file, 'base_layers', layers))} />
          </Labeled>
          <Labeled label="Base variants">
            <Variants value={file.base_variants} what="base variant" onChange={list => write(put(file, 'base_variants', list))} />
          </Labeled>
        </div>

        <div class="form-card">
          <h3>Body numbers</h3>
          <div class="hint">Rolled for each girl. Height sizes her, breasts her chest; others size the bones listed.</div>
          <Ranges value={body} names={['height', 'breasts', 'butt', 'hips']} empty="None yet." onChange={ranges => {
            const bones = Object.fromEntries(Object.entries(bodyBones).filter(([number]) => number in ranges));

            write(put(put(file, 'body', ranges), 'body_bones', bones));
          }} />
          {Object.keys(body).filter(number => number !== 'height' && number !== 'breasts').map(number => (
            <Labeled key={number} label={`Bones ${number} sizes`}>
              <Chips values={strings(bodyBones[number])} listId={`bones-${number}`} placeholder="A bone" onChange={list => write(put(file, 'body_bones', put(bodyBones, number, list)))} />
            </Labeled>
          ))}
        </div>

        <div class="form-card">
          <h3>Slots</h3>
          <div class="hint">Girls are rolled in this order, and needs and conflicts look at slots above. A clothing slot may be empty and comes off when she is stripped. Slots with the same tab share one on the customise screen.</div>
          <table style="border-collapse:collapse;width:100%;margin-bottom:8px">
            <thead><tr><th /><th>Slot</th><th>Empty chance</th><th>Default</th><th>Clothing</th><th>Tab</th><th /></tr></thead>
            <tbody>
              {slots.map((each, index) => {
                const id = String(each.id ?? '');
                const clothing = each.clothing === undefined ? CLOTHING_NAMES.includes(id) : each.clothing === true;

                return (
                  <tr key={index}>
                    <td><button class="btn ghost small" title="Up" onClick={() => move(index, -1)}>↑</button><button class="btn ghost small" title="Down" onClick={() => move(index, 1)}>↓</button></td>
                    <td><input class="input" style="width:110px" value={id} onInput={event => setSlot(index, { ...each, id: (event.target as HTMLInputElement).value.trim() })} /></td>
                    <td><input class="input" type="number" min={0} max={1} step={0.05} style="width:80px" value={Number(each.empty_chance ?? 0)} onInput={event => setSlot(index, put(each, 'empty_chance', Number((event.target as HTMLInputElement).value), 0))} /></td>
                    <td><input class="input" style="width:130px" placeholder="first part" value={String(each.default ?? '')} onInput={event => setSlot(index, put(each, 'default', (event.target as HTMLInputElement).value.trim()))} /></td>
                    <td><input type="checkbox" checked={clothing} title={each.clothing === undefined ? 'From its name' : ''}
                      onChange={event => { const on = (event.target as HTMLInputElement).checked; setSlot(index, put(each, 'clothing', on === CLOTHING_NAMES.includes(id) ? undefined : on)); }} /></td>
                    <td><input class="input" style="width:90px" placeholder={clothing ? 'clothes' : 'own'} value={String(each.tab ?? '')} onInput={event => setSlot(index, put(each, 'tab', (event.target as HTMLInputElement).value.trim()))} /></td>
                    <td><button class="btn ghost small" title="Remove" onClick={() => setSlots(slots.filter((_, at) => at !== index))}>✕</button></td>
                  </tr>
                );
              })}
            </tbody>
          </table>
          <button class="btn ghost small" onClick={() => { let n = slots.length + 1; while (slots.some(each => each.id === `slot_${n}`)) n++; setSlots([...slots, { id: `slot_${n}` }]); }}>Add a slot</button>
        </div>

        <div class="form-card">
          <h3>Colour groups</h3>
          <div class="hint">Parts take a group by name. A set picked for a girl colours every part in its group, so her hair and eyebrows match.</div>
          <div class="row" style="margin-bottom:10px;flex-wrap:wrap">
            {groups.map(each => <button key={each} class={'seg' + (each === openGroup ? ' on' : '')} onClick={() => setGroup(each)}>{each}</button>)}
            <input class="input" style="width:140px" placeholder="New group" value={newGroup} onInput={event => setNewGroup((event.target as HTMLInputElement).value)} />
            <button class="btn ghost small" onClick={() => { const id = newGroup.trim(); if (id && !(id in colours)) { write({ ...file, colours: { ...colours, [id]: [] } }); setGroup(id); } setNewGroup(''); }}>Add group</button>
          </div>
          {openGroup && (
            <>
              <table style="border-collapse:collapse;width:100%;margin-bottom:8px">
                <thead><tr><th>Set</th><th>Main</th><th>Highlight</th><th>Accent</th><th>Weight</th><th /></tr></thead>
                <tbody>
                  {sets.map((each, index) => (
                    <tr key={index}>
                      <td><input class="input" style="width:100px" value={String(each.id ?? '')} onInput={event => setSet(index, { ...each, id: (event.target as HTMLInputElement).value.trim() })} /></td>
                      {['main', 'highlight', 'accent'].map(channel => (
                        <td key={channel}>
                          <div class="row">
                            <input type="color" value={String(each[channel] ?? each.main ?? '#FFFFFF')} onInput={event => setSet(index, { ...each, [channel]: (event.target as HTMLInputElement).value.toUpperCase() })} />
                            <input class="input" style="width:80px" placeholder={channel === 'main' ? '#RRGGBB' : 'as main'} value={String(each[channel] ?? '')}
                              onInput={event => setSet(index, put(each, channel, (event.target as HTMLInputElement).value.trim()))} />
                          </div>
                        </td>
                      ))}
                      <td><input class="input" type="number" min={1} max={10000} style="width:70px" value={Number(each.weight ?? 1)} onInput={event => setSet(index, put(each, 'weight', Number((event.target as HTMLInputElement).value), 1))} /></td>
                      <td><button class="btn ghost small" title="Remove" onClick={() => setSets(sets.filter((_, at) => at !== index))}>✕</button></td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <div class="row">
                <button class="btn ghost small" onClick={() => setSets([...sets, { id: `set_${sets.length + 1}`, main: '#FFFFFF' }])}>Add a set</button>
                <button class="btn ghost small" onClick={() => { const next = { ...colours }; delete next[openGroup]; write(put(file, 'colours', next)); }}>Remove the {openGroup} group</button>
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
