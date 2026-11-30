/* The bed reference: the game's own bed, drawn in the viewport where the game puts it, so a scene on a bed or a sleeping clip can be made against the real thing and the character put where
   she has to be. The bed is Pleasure Horizons' and not Strut's, so it lives here, in the Pack Creator's link, and not in the Strut Toolkit. It is only a reference: it is not part of the
   model, not exported, and not saved in any file but the project's own setting for it. It is put inside the link's plugin (see `pc_bridge.js`), after `pc_bed_data.js`, which has the model.

   Where the game puts it (Pleasure Horizons, read from its code):
   - A scene on a bed (`Utils.getBedScenePositions`): the character's origin is the middle of the foot block moved `1 - bed_alignment_offset` blocks back, and she faces the way the bed
     points, toward its head (her -Z). A double bed's scene is on the line between the two beds: the halves are half a block either side.
   - A girl asleep (`GirlEntity.sleep`): she is put in the middle of the head block, half a block above the block's bottom, turned to face the way the bed points. A mob and a morphed
     player look the same in the game, so this is one placement. A girl who needs a double bed lies in the left half. */
const PcBed = (() => {
  const FORMATS = ['strut_model', 'strut_workspace'];
  const WORKSPACE = 'strut_workspace';
  const KEY = 'pc_bed';
  const STAGE = 'strut_stage';
  const FACE_NAMES = ['west', 'east', 'north', 'south', 'up', 'down'];
  const RAD = Math.PI / 180;
  /* How far above the bottom of the bed block she is put (GirlEntity.snapToBed: the block's y plus a half). */
  const ABOVE = 0.5;
  const PX = 16;

  let root = null;
  let templates = null;
  let material = null;
  let shown = '';
  let timer = null;
  let property = null;
  let panel = null;
  let styles = null;
  let action = null;

  /* ---------- What is saved with the project, and what the scene says ---------- */

  const number = (value, fallback) => (typeof value === 'number' && Number.isFinite(value) ? value : fallback);
  const inWorkspace = () => typeof Format !== 'undefined' && Format && Format.id === WORKSPACE;

  /** The scene's own data of the open project (Strut Scenes keeps it in one JSON text), or null. */
  function stage() {
    try {
      const text = String((typeof Project !== 'undefined' && Project && Project[STAGE]) || '');

      return text === '' ? null : JSON.parse(text);
    } catch (e) {
      return null;
    }
  }

  function sceneSettings() {
    if (!inWorkspace()) return null;

    const meta = stage();
    const settings = meta && meta.settings && typeof meta.settings === 'object' ? meta.settings : {};

    return { type: typeof settings.type === 'string' ? settings.type : '', offset: number(settings.bed_alignment_offset, 0) };
  }

  function saved() {
    try {
      const text = String((typeof Project !== 'undefined' && Project && Project[KEY]) || '');

      return text === '' ? null : JSON.parse(text);
    } catch (e) {
      return null;
    }
  }

  /** What to show now. A scene's offset is the scene's own, read every time, so it is applied as soon as the scene has one; a scene made for a bed starts with the bed on. */
  function current() {
    const kept = saved();
    const scene = sceneSettings();
    const state = {
      on: kept ? kept.on === true : !!(scene && scene.type === 'on_bed'),
      kind: kept && kept.kind === 'double' ? 'double' : 'single',
      use: kept && (kept.use === 'sleep' || kept.use === 'scene') ? kept.use : scene && scene.type === 'on_bed' ? 'scene' : scene ? 'scene' : 'sleep',
      side: kept && kept.side === 'right' ? 'right' : 'left',
      offset: kept ? number(kept.offset, 0) : 0,
    };

    if (scene) state.offset = scene.offset;

    return state;
  }

  function write(state) {
    if (typeof Project === 'undefined' || !Project) return;

    Project[KEY] = JSON.stringify({ on: state.on, kind: state.kind, use: state.use, side: state.side, offset: state.offset });
  }

  /** The offset is the scene's setting: a change made in the panel is written into it, so the layout that is exported carries it. Nothing else is ever written into the scene. */
  function writeOffset(value) {
    const meta = stage();

    if (!meta || !inWorkspace()) return;

    const settings = Object.assign({}, meta.settings && typeof meta.settings === 'object' ? meta.settings : {});

    if (!value) delete settings.bed_alignment_offset;
    else settings.bed_alignment_offset = Math.round(value * 1000) / 1000;

    meta.settings = settings;
    Project[STAGE] = JSON.stringify(meta);
  }

  /* ---------- Where each piece of bed goes, in the character's frame (pixels) ---------- */

  function placement(state) {
    const double = state.kind === 'double';

    if (state.use === 'scene') {
      const z = -(1 - state.offset) * PX;

      return double ? [['doubleBedL', -0.5 * PX, 0, z], ['doubleBedR', 0.5 * PX, 0, z]] : [['singleBed', 0, 0, z]];
    }

    /* She is in the head block; its foot block is a block behind her (+Z: she faces the head, -Z), and the bed's bottom is half a block under her. A double bed's other half is a block
       to the side: on her right (+X) when she lies in the left half. */
    const y = -ABOVE * PX;
    const z = PX;

    if (!double) return [['singleBed', 0, y, z]];

    return state.side === 'left' ? [['doubleBedL', 0, y, z], ['doubleBedR', PX, y, z]] : [['doubleBedR', 0, y, z], ['doubleBedL', -PX, y, z]];
  }

  /* ---------- The bed's shape, textured as the game has it ---------- */

  function faceCorners(name, x0, y0, z0, x1, y1, z1) {
    switch (name) {
      case 'north': return [[x1, y1, z0], [x0, y1, z0], [x0, y0, z0], [x1, y0, z0]];
      case 'south': return [[x0, y1, z1], [x1, y1, z1], [x1, y0, z1], [x0, y0, z1]];
      case 'east': return [[x1, y1, z1], [x1, y1, z0], [x1, y0, z0], [x1, y0, z1]];
      case 'west': return [[x0, y1, z0], [x0, y1, z1], [x0, y0, z1], [x0, y0, z0]];
      case 'up': return [[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]];
      default: return [[x0, y0, z1], [x1, y0, z1], [x1, y0, z0], [x0, y0, z0]];
    }
  }

  function cubeGeometry(cube) {
    const lo = cube.f.map((v, i) => Math.min(v, cube.t[i]) - cube.i);
    const hi = cube.f.map((v, i) => Math.max(v, cube.t[i]) + cube.i);
    const positions = [];
    const uvs = [];
    const index = [];

    for (const face of cube.faces) {
      const corners = faceCorners(FACE_NAMES[face[0]] || 'down', lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]);
      let uv = [[face[1], face[2]], [face[3], face[2]], [face[3], face[4]], [face[1], face[4]]];

      /* The game bakes the top and bottom with the image turned half a turn (Strut's BakedModelFactory), then a mirrored cube and a turned face. */
      if (face[0] === 4 || face[0] === 5) uv = [uv[2], uv[3], uv[0], uv[1]];
      if (cube.m) uv = [uv[1], uv[0], uv[3], uv[2]];

      for (let r = 0; r < Math.max(0, face[5]); r++) uv = [uv[3], uv[0], uv[1], uv[2]];

      const base = positions.length / 3;

      for (let i = 0; i < 4; i++) {
        positions.push(corners[i][0] - cube.o[0], corners[i][1] - cube.o[1], corners[i][2] - cube.o[2]);
        uvs.push(uv[i][0] / BED_UV[0], 1 - uv[i][1] / BED_UV[1]);
      }

      index.push(base, base + 1, base + 2, base, base + 2, base + 3);
    }

    const geometry = new THREE.BufferGeometry();

    geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
    geometry.setAttribute('uv', new THREE.Float32BufferAttribute(uvs, 2));
    geometry.setIndex(index);
    geometry.computeVertexNormals();

    return geometry;
  }

  function euler(object, rotation) {
    object.rotation.order = 'ZYX';
    object.rotation.set(rotation[0] * RAD, rotation[1] * RAD, rotation[2] * RAD);
  }

  function boneGroup(index, parentPivot) {
    const bone = BED_BONES[index];
    const group = new THREE.Group();

    group.name = bone.n;
    group.position.set(bone.v[0] - parentPivot[0], bone.v[1] - parentPivot[1], bone.v[2] - parentPivot[2]);
    euler(group, bone.r);

    for (const cube of bone.c) {
      const piece = new THREE.Mesh(cubeGeometry(cube), material);

      piece.position.set(cube.o[0] - bone.v[0], cube.o[1] - bone.v[1], cube.o[2] - bone.v[2]);
      euler(piece, cube.r);
      group.add(piece);
    }

    BED_BONES.forEach((child, childIndex) => {
      if (child.p === index) group.add(boneGroup(childIndex, bone.v));
    });

    return group;
  }

  function ensureTemplates() {
    if (templates) return templates;

    const map = new THREE.TextureLoader().load(BED_TEXTURE, () => redraw());

    if (THREE.SRGBColorSpace) map.colorSpace = THREE.SRGBColorSpace;

    map.magFilter = THREE.NearestFilter;
    map.minFilter = THREE.NearestFilter;
    material = new THREE.MeshLambertMaterial({ map, side: THREE.DoubleSide, transparent: true, alphaTest: 0.02 });
    templates = {};

    for (const name of ['singleBed', 'doubleBedL', 'doubleBedR']) {
      const index = BED_BONES.findIndex(bone => bone.n === name);

      if (index >= 0) templates[name] = boneGroup(index, [0, 0, 0]);
    }

    return templates;
  }

  function redraw() {
    try {
      for (const preview of (typeof Preview !== 'undefined' && Preview.all) || []) preview.render();
    } catch (e) { /* the next frame shows it */ }

    try { if (typeof Canvas !== 'undefined' && Canvas.updateView) Canvas.updateView({ elements: [], element_aspects: {} }); } catch (e) { /* nothing to update */ }
  }

  function remove() {
    if (root && typeof Canvas !== 'undefined' && Canvas.scene) Canvas.scene.remove(root);

    root = null;
    shown = '';
    redraw();
  }

  /** Puts the bed in the viewport as the open project says, or takes it away. */
  function sync() {
    const usable = typeof Canvas !== 'undefined' && Canvas.scene && typeof THREE !== 'undefined' && typeof Project !== 'undefined' && Project && typeof Format !== 'undefined' && Format && FORMATS.includes(Format.id);

    if (!usable) {
      if (root) remove();
      return;
    }

    const state = current();

    if (!state.on) {
      if (root) remove();
      return;
    }

    const key = JSON.stringify(state);

    if (root && key === shown && root.parent) return;

    const made = ensureTemplates();

    if (!root) {
      root = new THREE.Group();
      root.name = 'pc_bed_reference';
    }

    root.clear();

    for (const [bone, x, y, z] of placement(state)) {
      const template = made[bone];

      if (!template) continue;

      const wrapper = new THREE.Group();

      wrapper.position.set(x, y, z);
      wrapper.add(template.clone(true));
      root.add(wrapper);
    }

    if (!root.parent) Canvas.scene.add(root);

    shown = key;
    redraw();
  }

  /* ---------- What the bed is made of, for the Strut Toolkit's physics preview ---------- */

  /** The boxes of the bed that is shown now, in the world, in pixels: [{ min: [x, y, z], max: [x, y, z] }, ...] (none when it is hidden). One box for each piece of the bed, so
      a part of a character that is meant to rest on or press into the bed does, in the Strut Toolkit's preview of a scene with physics. A piece that is turned is boxed
      by the space it takes, which is a little more than it is. */
  function colliders() {
    if (!root || !root.parent || typeof THREE === 'undefined') return [];

    const out = [];

    root.updateMatrixWorld(true);
    root.traverse(object => {
      if (!object.isMesh) return;

      const box = new THREE.Box3().setFromObject(object);

      if (box.isEmpty()) return;

      out.push({ min: [box.min.x, box.min.y, box.min.z], max: [box.max.x, box.max.y, box.max.z] });
    });

    return out;
  }

  /* ---------- The panel ---------- */

  const CSS = `
    .pc_bed { padding: 8px 10px; box-sizing: border-box; height: 100%; max-height: calc(100vh - 140px); overflow-y: auto; }
    .pc_bed label { display: flex; align-items: center; gap: 6px; margin: 6px 0; }
    .pc_bed .pc_row { display: flex; align-items: center; gap: 8px; margin: 6px 0; }
    .pc_bed .pc_row > span:first-child { min-width: 82px; color: var(--color-subtle_text); }
    .pc_bed input[type=number] { flex: 1; min-width: 0; }
    .pc_bed .pc_note { margin: 8px 0 0 0; padding: 6px 8px; border-left: 3px solid var(--color-accent, #3a7bd5); background: var(--color-back); color: var(--color-subtle_text); font-size: 0.88em; line-height: 1.35; }
    .pc_bed .pc_head { font-weight: bold; }
    .pc_bed .pc_seg { display: flex; border: 1px solid var(--color-border); border-radius: 3px; overflow: hidden; flex: 1; }
    .pc_bed .pc_seg span { flex: 1; text-align: center; padding: 3px 6px; cursor: pointer; background: var(--color-button); }
    .pc_bed .pc_seg span.on { background: var(--color-accent, #3a7bd5); color: var(--color-light, #fff); }
  `;

  function note(state, scene) {
    if (state.use === 'scene') {
      return 'The bed is where the game puts it for a scene on a bed: the middle of its foot block ' + (1 - state.offset).toFixed(2) + ' blocks in front of the character\'s origin'
        + (state.kind === 'double' ? ', and the scene is on the line between the two beds' : '')
        + '. ' + (scene ? 'The offset is this scene\'s bed_alignment_offset' + (state.offset === 0 ? ' (the scene has none, so 0)' : '') + '; a change here is saved into the scene.' : 'In a scene this is the scene\'s bed_alignment_offset.');
    }

    return 'A girl asleep is put in the middle of the head block, half a block above the bed\'s bottom, facing the way the bed points. The bed is drawn where it is then, so her clip can be made against it. A girl who needs a double bed lies in the left half.';
  }

  function createPanel() {
    if (panel || typeof Panel === 'undefined') return;

    styles = Blockbench.addCSS(CSS);
    panel = new Panel('pc_bed', {
      name: 'Bed',
      icon: 'single_bed',
      growable: true,
      resizable: true,
      condition: { formats: FORMATS, modes: ['edit', 'animate'] },
      default_position: { slot: 'right_bar', float_position: [0, 0], float_size: [300, 330], height: 330 },
      component: {
        data() {
          return { s: current(), scene: sceneSettings() !== null };
        },
        created() {
          /* The project can change under the panel: another project, or the scene's own settings. */
          this.timer = setInterval(() => this.pull(), 600);
        },
        beforeDestroy() {
          clearInterval(this.timer);
        },
        computed: {
          text() {
            return note(this.s, this.scene);
          },
        },
        methods: {
          pull() {
            const next = current();

            this.scene = sceneSettings() !== null;

            if (JSON.stringify(next) !== JSON.stringify(this.s)) this.s = next;
          },
          set(key, value) {
            const next = Object.assign({}, this.s);

            next[key] = value;

            if (key === 'offset') writeOffset(number(value, 0));

            write(next);
            this.s = next;
            sync();
          },
        },
        template: `
          <div class="pc_bed">
            <label><input type="checkbox" :checked="s.on" @change="set('on', $event.target.checked)"> <span class="pc_head">Show the game's bed</span></label>
            <template v-if="s.on">
              <div class="pc_row"><span>For</span>
                <div class="pc_seg">
                  <span :class="{on: s.use === 'scene'}" @click="set('use', 'scene')">A scene on a bed</span>
                  <span :class="{on: s.use === 'sleep'}" @click="set('use', 'sleep')">Sleeping</span>
                </div>
              </div>
              <div class="pc_row"><span>Bed</span>
                <div class="pc_seg">
                  <span :class="{on: s.kind === 'single'}" @click="set('kind', 'single')">Single</span>
                  <span :class="{on: s.kind === 'double'}" @click="set('kind', 'double')">Double</span>
                </div>
              </div>
              <div class="pc_row" v-if="s.use === 'scene'"><span>Bed offset</span><input type="number" step="0.05" :value="s.offset" @change="set('offset', Number($event.target.value))"><span>blocks</span></div>
              <div class="pc_row" v-if="s.use === 'sleep' && s.kind === 'double'"><span>Lies in</span>
                <div class="pc_seg">
                  <span :class="{on: s.side === 'left'}" @click="set('side', 'left')">The left half</span>
                  <span :class="{on: s.side === 'right'}" @click="set('side', 'right')">The right half</span>
                </div>
              </div>
              <div class="pc_note">{{ text }}</div>
            </template>
            <div class="pc_note" v-else>Shows the game's own bed in the viewport, where the game puts it, to make a scene on a bed or a sleeping clip against. It is only a reference: it is not part of the model and is not exported.</div>
          </div>`,
      },
    });
  }

  /* ---------- Loading ---------- */

  const onProject = () => sync();

  function load() {
    try {
      if (typeof Property !== 'undefined' && typeof ModelProject !== 'undefined') {
        property = new Property(ModelProject, 'string', KEY, { label: 'Pack Creator Bed Reference', condition: { formats: FORMATS }, exposed: false, values: [] });
      }
    } catch (e) { property = null; }

    Blockbench.on('select_project', onProject);
    Blockbench.on('load_project', onProject);
    Blockbench.on('unselect_project', remove);
    createPanel();

    /* Offered to other plugins (the Strut Toolkit's physics preview) as a function, so it is always the bed that is shown now. */
    globalThis.pcBedColliders = colliders;

    try {
      if (typeof BarItems !== 'undefined' && BarItems.pc_toggle_bed) BarItems.pc_toggle_bed.delete();

      action = new Action('pc_toggle_bed', {
        name: 'Pack Creator: Show or Hide the Game\'s Bed',
        icon: 'single_bed',
        description: 'Shows the game\'s bed in the viewport, where the game puts it for a scene on a bed or a sleeping clip, as a reference. Set what it is for in the Bed panel',
        category: 'view',
        condition: () => typeof Format !== 'undefined' && Format && FORMATS.includes(Format.id),
        click() {
          const state = current();

          state.on = !state.on;
          write(state);
          sync();
        },
      });
      MenuBar.addAction(action, 'view');
    } catch (e) { /* the panel still works */ }

    timer = setInterval(sync, 600);
  }

  function unload() {
    Blockbench.removeListener('select_project', onProject);
    Blockbench.removeListener('load_project', onProject);
    Blockbench.removeListener('unselect_project', remove);

    if (timer) clearInterval(timer);

    timer = null;
    remove();

    if (globalThis.pcBedColliders === colliders) delete globalThis.pcBedColliders;

    try { if (action) action.delete(); } catch (e) { /* gone */ }
    try { if (panel) panel.delete(); } catch (e) { /* gone */ }
    try { if (styles) styles.delete(); } catch (e) { /* gone */ }
    try { if (property) property.delete(); } catch (e) { /* gone */ }

    action = null;
    panel = null;
    styles = null;
    property = null;
  }

  return { load, unload };
})();
