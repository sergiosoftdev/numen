import '@fontsource-variable/pixelify-sans';
import init, { World } from './pkg/numen_sim.js';
import './style.css';
import { preloadIcons } from './icons';
import { backupSave, getSave, putSave, type SaveRecord } from './save';
import { Renderer } from './render';
import {
  AGE_NAMES,
  GOODS,
  TECHS,
  KS,
  MAP,
  TOOLS,
  switchMap,
  VS,
  clearNameCaches,
  kingdomName,
  renameKingdom,
  renameVillage,
  state,
  views,
  villageName,
  year,
  type Selection,
} from './state';
import { SPEEDS, UI, type Actions } from './ui';
import { ContextMenu, type CtxData, type CtxItem } from './ctxmenu';
import { ambient } from './ambient';
import { checkAchievements } from './achievements';
import { Tutorial } from './tutorial';

const BASE_TPS = 20;
const MAX_TICKS_PER_FRAME = 120;
/** Milisegundos por fotograma que puede gastar el simulador (a 120 Hz el fotograma dura 8,3 ms). */
const SIM_BUDGET_MS = 4.5;

const randomSeed = () => (Math.random() * 0xffffffff) >>> 0;

/** Semilla pedida desde el menú (se guarda para el arranque siguiente) o una al azar. */
function takeSeed(): number {
  try {
    const v = localStorage.getItem('numen.seed');
    localStorage.removeItem('numen.seed');
    if (v !== null && v !== '') return Number(v) >>> 0;
  } catch {
    // sin almacenamiento
  }
  return randomSeed();
}

function newGame(seed = takeSeed()) {
  if (!state.world) state.world = new World(MAP, MAP, seed);
  else state.world.regenerate(seed);
}

async function main() {
  state.wasm = await init();
  await Promise.all([preloadIcons(), document.fonts.load('500 16px "Pixelify Sans Variable"')]);
  newGame();
  if (import.meta.env.DEV) (window as unknown as { __numen: typeof state }).__numen = state;

  const canvas = document.getElementById('game') as HTMLCanvasElement;
  const ui = new UI(document.getElementById('ui')!, makeActions());
  const renderer = new Renderer(canvas, ui.minimap);
  if (import.meta.env.DEV) (window as unknown as { __renderer: Renderer }).__renderer = renderer;
  renderer.recolorAll();

  // ---- Guardar y cargar ----
  const aliveKingdoms = () => {
    const k = views.kingdoms();
    let n = 0;
    for (let i = 0; i < k.length; i += KS) if (k[i] === 1) n++;
    return n;
  };

  // Si la partida guardada no se pudo abrir, no se pisa con autoguardados hasta que el jugador decida.
  let autosaveBlocked = false;

  async function saveGame(manual: boolean) {
    if (!manual && autosaveBlocked) return;
    if (manual) autosaveBlocked = false;
    try {
      await putSave({
        bytes: state.world.save(),
        meta: { savedAt: Date.now(), year: year(), pop: state.world.count(), kingdoms: aliveKingdoms() },
        ui: {
          cam: { x: cam.x, y: cam.y, zoom: cam.zoom / devicePixelRatio },
          speed: state.speed,
          showTerritory: state.showTerritory,
          showNames: state.showNames,
          showResources: state.showResources,
          chronicle: ui.chronicleData(),
        },
      });
      ui.toast(manual ? `Partida guardada · año ${year()}` : 'Autoguardado');
    } catch {
      ui.toast('No se pudo guardar la partida', 'warn');
    }
  }

  async function loadGame(silent: boolean): Promise<boolean> {
    try {
      const rec = await getSave();
      if (!rec) {
        if (!silent) ui.toast('No hay ninguna partida guardada', 'warn');
        return false;
      }
      const loaded = World.from_save(rec.bytes);
      if (loaded.width() !== MAP) {
        // Las partidas del mapa pequeño (512) no caben en el mapa nuevo (1024): se conservan, pero no se abren.
        // La partida es de otro tamaño de mundo: se recarga con el tamaño de la partida y se abre sola.
        const size = loaded.width();
        loaded.free();
        switchMap(size, false);
        return false;
      }
      const old = state.world;
      state.world = loaded;
      old?.free();
      clearNameCaches();
      state.selection = null;
      state.speed = rec.ui.speed;
      state.paused = false;
      state.showTerritory = rec.ui.showTerritory;
      state.showNames = rec.ui.showNames;
      state.showResources = rec.ui.showResources;
      cam.x = rec.ui.cam.x;
      cam.y = rec.ui.cam.y;
      cam.zoom = clampZoom(rec.ui.cam.zoom * devicePixelRatio);
      zoomTarget = cam.zoom;
      renderer.recolorAll();
      ui.setChronicle(rec.ui.chronicle);
      ui.sync();
      ui.refresh();
      ui.toast(`Partida cargada · año ${rec.meta.year}`);
      return true;
    } catch {
      autosaveBlocked = true;
      void backupSave().catch(() => undefined);
      ui.toast('No se pudo abrir la partida guardada. Se conserva una copia y no se sobrescribe sola', 'warn');
      return false;
    }
  }

  // ---- Cámara ----
  const { cam } = state;
  let minZoom = 1;
  const maxZoom = () => 64 * devicePixelRatio;
  const clampZoom = (z: number) => Math.min(maxZoom(), Math.max(minZoom, z));
  let fly: { x: number; y: number; zoom: number } | null = null;
  // Zoom suave: la rueda mueve el objetivo y la cámara lo persigue anclada al cursor.
  let zoomTarget = cam.zoom;
  const zoomAnchor = { x: 0, y: 0 };

  function resize() {
    canvas.width = Math.floor(innerWidth * devicePixelRatio);
    canvas.height = Math.floor(innerHeight * devicePixelRatio);
    minZoom = (Math.min(canvas.width, canvas.height) / MAP) * 0.6;
    cam.zoom = clampZoom(cam.zoom);
    zoomTarget = clampZoom(zoomTarget);
  }
  resize();
  cam.zoom = Math.min(canvas.width, canvas.height) / MAP;
  zoomTarget = cam.zoom;
  addEventListener('resize', resize);

  // ---- Acciones de la UI ----
  function makeActions(): Actions {
    return {
      exportSave() {
        void (async () => {
          await saveGame(true);
          const rec = await getSave();
          if (!rec) return ui.toast('No hay nada que exportar', 'warn');
          // Archivo: 4 bytes con el tamaño de la cabecera, cabecera JSON (meta y estado de la interfaz) y los bytes de la partida.
          const head = new TextEncoder().encode(JSON.stringify({ meta: rec.meta, ui: rec.ui }));
          const out = new Uint8Array(4 + head.length + rec.bytes.length);
          new DataView(out.buffer).setUint32(0, head.length);
          out.set(head, 4);
          out.set(rec.bytes, 4 + head.length);
          const a = document.createElement('a');
          a.href = URL.createObjectURL(new Blob([out], { type: 'application/octet-stream' }));
          a.download = `numen-año-${rec.meta.year}.numen`;
          a.click();
          setTimeout(() => URL.revokeObjectURL(a.href), 4000);
          ui.toast('Partida exportada: llévatela donde quieras');
        })();
      },
      importSave() {
        const input = document.createElement('input');
        input.type = 'file';
        input.accept = '.numen';
        input.onchange = () => {
          const file = input.files?.[0];
          if (!file) return;
          void file.arrayBuffer().then(async (buf) => {
            try {
              const view = new DataView(buf);
              const hl = view.getUint32(0);
              const head = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 4, hl))) as Pick<SaveRecord, 'meta' | 'ui'>;
              const bytes = new Uint8Array(buf, 4 + hl);
              const probe = World.from_save(bytes);
              const size = probe.width();
              probe.free();
              await putSave({ bytes: new Uint8Array(bytes), meta: head.meta, ui: head.ui });
              ui.toast('Partida importada: recargando…');
              if (size === MAP) location.reload();
              else switchMap(size, false);
            } catch {
              ui.toast('Ese archivo no es una partida válida', 'warn');
            }
          });
        };
        input.click();
      },
      nukeMode(launcher) {
        state.targeting = { launcher, mode: 'nuke' };
        document.body.classList.add('targeting');
        ui.refresh();
      },
      targetMode(launcher, mode) {
        state.targeting = { launcher, mode };
        document.body.classList.add('targeting');
        ui.refresh();
      },
      selectTool(id) {
        state.tool = TOOLS.find((t) => t.id === id) ?? state.tool;
        ui.sync();
      },
      setSpeed(s) {
        state.speed = s;
        state.paused = false;
        ui.sync();
      },
      togglePause() {
        state.paused = !state.paused;
        ui.sync();
      },
      setBrush(n) {
        state.brush = Math.min(24, Math.max(1, n));
        ui.sync();
      },
      toggleTerritory() {
        state.showTerritory = !state.showTerritory;
        ui.sync();
      },
      toggleNames() {
        state.showNames = !state.showNames;
        ui.sync();
      },
      diplomacy(a, b, war) {
        if (war) state.world.declare_war(a, b);
        else state.world.make_peace(a, b);
        ui.refresh();
      },
      save() {
        void saveGame(true);
      },
      load() {
        void ui.confirm('¿Cargar la partida guardada? Se perderá lo que no hayas guardado.').then((ok) => {
          if (ok) void loadGame(false);
        });
      },
      toggleAtlas() {
        ui.toggleAtlas();
      },
      rename(kind, id, name) {
        if (kind === 'village') renameVillage(id, name);
        else renameKingdom(id, name);
        ui.refresh();
      },
      toggleResources() {
        state.showResources = !state.showResources;
        ui.sync();
      },
      newWorld(size, seed) {
        void ui
          .confirm(size && size !== MAP ? `¿Crear un mundo nuevo de ${size} × ${size}? La página se recarga y se pierde la partida actual.` : '¿Crear un mundo nuevo? Se pierde la partida actual (la guardada no se toca hasta que guardes otra vez).')
          .then((ok) => {
            if (!ok) return;
            if (seed !== undefined) {
              try {
                localStorage.setItem('numen.seed', String(seed));
              } catch {
                // sin almacenamiento
              }
            }
            if ((size && size !== MAP) || seed !== undefined) {
              switchMap(size ?? MAP, true);
              return;
            }
            autosaveBlocked = false;
            clearNameCaches();
            state.selection = null;
            newGame();
            ui.clearChronicle();
            renderer.recolorAll();
            ui.refresh();
          });
      },
      select(sel: Selection | null) {
        state.selection = sel;
        ui.refresh();
      },
      focus(x, y, zoom) {
        fly = { x, y, zoom: clampZoom(zoom ?? cam.zoom) };
      },
      jump(x, y) {
        fly = null;
        cam.x = x;
        cam.y = y;
      },
    };
  }
  const actions = makeActions();

  // ---- Entrada ----
  const pointer = { x: 0, y: 0, down: false, panning: false, startX: 0, startY: 0, moved: false, button: 0 };
  const ctx = new ContextMenu();
  const keys = new Set<string>();
  const dpr = () => devicePixelRatio;

  canvas.addEventListener('contextmenu', (e) => e.preventDefault());
  canvas.addEventListener('pointerdown', (e) => {
    try {
      canvas.setPointerCapture(e.pointerId);
    } catch {
      // pointer ya liberado: seguimos sin captura
    }
    pointer.down = true;
    pointer.moved = false;
    pointer.button = e.button;
    pointer.panning = e.button !== 0 || state.tool.kind === 'inspect';
    pointer.x = pointer.startX = e.offsetX * dpr();
    pointer.y = pointer.startY = e.offsetY * dpr();
    fly = null;
    // Puntería de un misil nuclear ordenado por el jugador: un clic elige ciudad o país.
    if (state.targeting && e.button === 0) {
      const p = renderer.toWorld(pointer.x, pointer.y);
      const { launcher, mode } = state.targeting;
      const village = state.world.village_at(p.x, p.y, 14);
      let code: number;
      if (mode !== 'nuke') {
        // Guerra o paz con el reino que se señale (por su territorio o por una de sus aldeas).
        const owner = village >= 0 ? state.world.village_info(village)[2] : state.world.owner_at(p.x, p.y);
        if (owner >= 0 && owner !== launcher) {
          actions.diplomacy(launcher, owner, mode === 'war');
          code = 0;
        } else code = 2;
      } else if (village >= 0) code = state.world.force_nuke(launcher, village);
      else {
        const owner = state.world.owner_at(p.x, p.y);
        code = owner >= 0 ? state.world.force_nuke_kingdom(launcher, owner) : 2;
      }
      if (code === 0) {
        state.targeting = null;
        document.body.classList.remove('targeting');
        ui.refresh();
      } else if (code === 1) ui.toast('Ese reino no domina la energía atómica', 'warn');
      else if (code === 3) ui.toast('Ya tiene un misil en vuelo', 'warn');
      else ui.toast('Objetivo no válido: elige una ciudad o un país enemigo', 'warn');
      pointer.down = false;
      pointer.panning = false;
      return;
    }
    // Poderes que cuestan fe: un clic, un uso.
    if (!pointer.panning && state.tool.kind === 'divine') {
      const p = renderer.toWorld(pointer.x, pointer.y);
      const tool = state.tool;
      if (state.world.faith() < (tool.cost ?? 0)) ui.toast('Fe insuficiente', 'warn');
      else if (state.world.divine(tool.power ?? 0, p.x, p.y)) {
        state.world.spend_faith(tool.cost ?? 0);
        renderer.flashes.push({ x: p.x, y: p.y, r: tool.id === 'volcano' ? 8 : 6, life: 1 });
      } else ui.toast('No hay ninguna aldea cerca', 'warn');
    }
    if (!pointer.panning && (state.tool.kind === 'smite' || state.tool.kind === 'miracle')) {
      const p = renderer.toWorld(pointer.x, pointer.y);
      const tool = state.tool;
      if (tool.id === 'bless' && state.world.village_at(p.x, p.y, 14) < 0) {
        ui.toast('No hay ninguna aldea cerca para bendecir', 'warn');
      } else if (!state.world.spend_faith(tool.cost ?? 0)) {
        ui.toast('Fe insuficiente', 'warn');
      } else if (tool.kind === 'smite') {
        state.world.smite(p.x, p.y, state.brush);
        renderer.flashes.push({ x: p.x, y: p.y, r: state.brush, life: 1 });
      } else if (tool.id === 'rain') {
        state.world.miracle_rain();
        ui.toast('Llueve sobre el mundo: acaba la sequía');
      } else {
        state.world.bless(p.x, p.y);
        renderer.flashes.push({ x: p.x, y: p.y, r: 6, life: 1 });
      }
    }
    // Humanos: un clic, una persona. No se repite al mantener pulsado.
    if (!pointer.panning && state.tool.kind === 'spawn') {
      const p = renderer.toWorld(pointer.x, pointer.y);
      state.world.spawn(p.x, p.y, state.tool.count ?? 1);
    }
  });
  canvas.addEventListener('pointermove', (e) => {
    const nx = e.offsetX * dpr();
    const ny = e.offsetY * dpr();
    if (pointer.down) {
      if (Math.hypot(nx - pointer.startX, ny - pointer.startY) > 5 * dpr()) pointer.moved = true;
      if (pointer.panning && pointer.moved) {
        cam.x -= (nx - pointer.x) / cam.zoom;
        cam.y -= (ny - pointer.y) / cam.zoom;
      }
    }
    pointer.x = nx;
    pointer.y = ny;
    renderer.pointer.x = nx;
    renderer.pointer.y = ny;
  });
  canvas.addEventListener('pointerup', (e) => {
    if (pointer.down && !pointer.moved && pointer.button === 2) openContext(e.clientX, e.clientY);
    else if (pointer.down && !pointer.moved && state.tool.kind === 'inspect') inspectAt(pointer.x, pointer.y);
    pointer.down = false;
    pointer.panning = false;
  });
  canvas.addEventListener('pointercancel', () => {
    pointer.down = false;
    pointer.panning = false;
  });
  canvas.addEventListener(
    'wheel',
    (e) => {
      e.preventDefault();
      fly = null;
      // Ratón de rueda: ~100 por muesca. Trackpad y pellizco: deltas pequeños, de ahí el factor distinto.
      const dy = e.deltaMode === 1 ? e.deltaY * 33 : e.deltaY;
      const sens = e.ctrlKey ? 0.012 : 0.0042;
      zoomTarget = clampZoom(zoomTarget * Math.exp(-dy * sens));
      zoomAnchor.x = e.offsetX * dpr();
      zoomAnchor.y = e.offsetY * dpr();
    },
    { passive: false },
  );

  // ---- Menú contextual (botón derecho) ----
  /** Gasta fe y ejecuta un poder; si no alcanza o no hay efecto, avisa. */
  const power = (cost: number, fn: () => boolean) => () => {
    if (state.world.faith() < cost) return ui.toast('Fe insuficiente', 'warn');
    if (fn()) state.world.spend_faith(cost);
    else ui.toast('No hay ninguna aldea cerca', 'warn');
  };

  function kingdomMenu(k: number, at: { x: number; y: number }): CtxData {
    const info = state.world.kingdom_info(k);
    const war = state.world.kingdom_war(k);
    const w2 = state.world.kingdom_war2(k);
    const cap = info[3] >= 0 ? villagePos(info[3]) : null;
    const atWar = war[3] === 1;
    const items: CtxItem[] = [
      { icon: 'crown', label: 'Ver reino', hint: 'Ficha', onSelect: () => actions.select({ kind: 'kingdom', id: k }) },
      { icon: 'coin', label: 'Economía', onSelect: () => ui.openEconomy(k) },
      { icon: 'sword', label: 'Militar', onSelect: () => ui.openMilitary(k) },
      { icon: 'scroll', label: 'Diplomacia', onSelect: () => ui.openDiplomacy(k) },
      { icon: 'book', label: 'Atlas', onSelect: () => ui.openAtlas(k) },
      { icon: 'crown', label: 'Gobernar este reino', hint: 'jugar como él', onSelect: () => { state.world.set_player(k); ui.toast(`Ahora gobiernas ${kingdomName(k)}`); ui.openGov(); } },
      { icon: 'eye', label: 'Ver con sus ojos', hint: 'niebla de guerra', onSelect: () => { state.fogAs = k; ui.refresh(); } },
      { icon: 'target', label: 'Ir a la capital', disabled: !cap, onSelect: () => cap && actions.focus(cap[0], cap[1], 10 * dpr()) },
      { section: 'Guerra y paz' },
      { icon: 'sword', label: 'Declarar guerra a…', hint: 'elige objetivo', danger: true, onSelect: () => actions.targetMode(k, 'war') },
      { icon: 'sprout', label: 'Imponer la paz', disabled: !atWar, hint: atWar ? '' : 'no está en guerra', onSelect: () => {
          const wars = Array.from(state.world.wars_info());
          for (let i = 0; i < wars.length; i += 3) if (wars[i] === k || wars[i + 1] === k) actions.diplomacy(wars[i], wars[i + 1], false);
        } },
      { icon: 'skull', label: 'Lanzar misil nuclear…', danger: true, disabled: w2[5] < 1, hint: w2[5] < 1 ? 'sin energía atómica' : 'elige objetivo', onSelect: () => actions.nukeMode(k) },
      { section: 'Poderes divinos' },
      { icon: 'star', label: 'Bendecir su capital', hint: '40', disabled: !cap, onSelect: power(40, () => state.world.bless(cap![0], cap![1])) },
      { icon: 'gem', label: 'Inspirar a sus sabios', hint: '70', disabled: !cap, onSelect: power(70, () => state.world.divine(5, cap![0], cap![1])) },
      { icon: 'leaf', label: 'Curar sus epidemias', hint: '35', disabled: !cap, onSelect: power(35, () => state.world.divine(6, cap![0], cap![1])) },
    ];
    void at;
    return { title: `Reino de ${kingdomName(k)}`, sub: `${Math.round(info[1]).toLocaleString('es-ES')} hab. · ${info[2]} poblados`, kingdom: k, items };
  }

  function villageMenu(v: number, p: { x: number; y: number }): CtxData {
    const info = state.world.village_info(v);
    const k = info[2];
    const items: CtxItem[] = [
      { icon: 'home', label: 'Ver aldea', onSelect: () => actions.select({ kind: 'village', id: v }) },
      { icon: 'target', label: 'Centrar cámara', onSelect: () => actions.focus(info[0], info[1], 12 * dpr()) },
      { icon: 'crown', label: `Reino de ${kingdomName(k)}`, hint: 'abrir menú', onSelect: () => ui.openKingdomMenuAt(k) },
      { section: 'Poderes divinos' },
      { icon: 'star', label: 'Bendecir', hint: '40', onSelect: power(40, () => state.world.bless(info[0], info[1])) },
      { icon: 'sprout', label: 'Cosecha excelente', hint: '45', onSelect: power(45, () => state.world.divine(8, info[0], info[1])) },
      { icon: 'leaf', label: 'Curar epidemia', hint: '35', onSelect: power(35, () => state.world.divine(6, info[0], info[1])) },
      { icon: 'skull', label: 'Desatar plaga', hint: '50', danger: true, onSelect: power(50, () => state.world.divine(2, info[0], info[1])) },
      { icon: 'target', label: 'Terremoto', hint: '45', danger: true, onSelect: power(45, () => state.world.divine(4, info[0], info[1])) },
      { icon: 'bolt', label: 'Bombardeo', hint: '60', danger: true, onSelect: power(60, () => (state.world.divine(11, p.x, p.y), true)) },
      { icon: 'skull', label: 'Bomba nuclear aquí', hint: '250', danger: true, onSelect: power(250, () => (state.world.divine(10, p.x, p.y), true)) },
    ];
    return { title: villageName(v), sub: `${Math.round(info[3]).toLocaleString('es-ES')} hab. · Reino de ${kingdomName(k)}`, kingdom: k, items };
  }

  function groundMenu(p: { x: number; y: number }): CtxData {
    const spawn = (n: number) => () => state.world.spawn(p.x, p.y, n);
    const items: CtxItem[] = [
      { icon: 'human', label: 'Crear un humano', onSelect: spawn(1) },
      { icon: 'users', label: 'Crear una familia', hint: '6', onSelect: spawn(6) },
      { icon: 'home', label: 'Crear una tribu', hint: '25', onSelect: spawn(25) },
      { icon: 'target', label: 'Centrar cámara aquí', onSelect: () => actions.focus(p.x, p.y, cam.zoom) },
      { section: 'Poderes divinos' },
      { icon: 'bolt', label: 'Fulminar', hint: '6', onSelect: power(6, () => (state.world.smite(p.x, p.y, state.brush), renderer.flashes.push({ x: p.x, y: p.y, r: state.brush, life: 1 }), true)) },
      { icon: 'mountain', label: 'Hacer estallar un volcán', hint: '120', danger: true, onSelect: power(120, () => (state.world.divine(3, p.x, p.y), true)) },
      { icon: 'bolt', label: 'Bombardeo', hint: '60', danger: true, onSelect: power(60, () => (state.world.divine(11, p.x, p.y), true)) },
      { icon: 'skull', label: 'Bomba nuclear', hint: '250', danger: true, onSelect: power(250, () => (state.world.divine(10, p.x, p.y), true)) },
    ];
    return { title: 'Terreno', sub: `Casilla ${Math.floor(p.x)}, ${Math.floor(p.y)}`, items };
  }

  function openContext(cx: number, cy: number, forceKingdom?: number) {
    const p = renderer.toWorld(pointer.x, pointer.y);
    const reach = Math.max(3, (16 * dpr()) / cam.zoom);
    const v = state.world.village_at(p.x, p.y, reach);
    let data: CtxData;
    if (forceKingdom !== undefined) data = kingdomMenu(forceKingdom, p);
    else if (v >= 0) data = villageMenu(v, p);
    else {
      const k = state.world.owner_at(p.x, p.y);
      data = k >= 0 ? kingdomMenu(k, p) : groundMenu(p);
    }
    ctx.show(cx, cy, data);
  }
  ui.setKingdomMenuOpener((k) => openContext(pointer.x / dpr() + 14, pointer.y / dpr() + 14, k));

  function inspectAt(sx: number, sy: number) {
    const p = renderer.toWorld(sx, sy);
    const reach = Math.max(3, (16 * dpr()) / cam.zoom);
    const v = state.world.village_at(p.x, p.y, reach);
    if (v >= 0) return actions.select({ kind: 'village', id: v });
    const k = state.world.owner_at(p.x, p.y);
    actions.select(k >= 0 ? { kind: 'kingdom', id: k } : null);
  }

  addEventListener('keydown', (e) => {
    if ((e.target as HTMLElement).tagName === 'INPUT') return;
    const k = e.key.toLowerCase();
    if (e.metaKey || e.ctrlKey) {
      if (k === 's') {
        e.preventDefault();
        void saveGame(true);
      }
      return;
    }
    keys.add(k);
    const n = Number(k);
    const inGroup = ui.groupTools();
    if (k === 'tab') {
      e.preventDefault();
      ui.cycleGroup();
    } else if (n >= 1 && n <= inGroup.length) actions.selectTool(inGroup[n - 1].id);
    else if (k === 'p' || k === ' ') {
      e.preventDefault();
      actions.togglePause();
    } else if (k === 't') actions.toggleTerritory();
    else if (k === 'n') actions.toggleNames();
    else if (k === 'r') actions.toggleResources();
    else if (k === 'l') actions.toggleAtlas();
    else if (k === 'c') ui.toggleChronicle();
    else if (k === 'k') ui.toggleRanking();
    else if (k === 'e') ui.toggleEconomy();
    else if (k === 'g') ui.toggleMilitary();
    else if (k === 'v') {
      state.spectator = !state.spectator;
      ui.toast(state.spectator ? 'Modo espectador: la cámara seguirá los grandes sucesos' : 'Modo espectador desactivado');
      ui.sync();
    }
    else if (k === 'm') ui.toggleMinimap();
    else if (k === '[') actions.setBrush(state.brush - 1);
    else if (k === ']') actions.setBrush(state.brush + 1);
    else if (k === 'escape') {
      if (state.targeting) {
        state.targeting = null;
        document.body.classList.remove('targeting');
        ui.refresh();
      } else if (ui.atlasOpen) ui.toggleAtlas();
      else actions.select(null);
    }
    else if (k === '+' || k === '=') actions.setSpeed(SPEEDS[Math.min(SPEEDS.indexOf(state.speed) + 1, SPEEDS.length - 1)]);
    else if (k === '-') actions.setSpeed(SPEEDS[Math.max(SPEEDS.indexOf(state.speed) - 1, 0)]);
  });
  addEventListener('keyup', (e) => keys.delete(e.key.toLowerCase()));

  function applyTool() {
    if (!pointer.down || pointer.panning) return;
    const { tool, brush, world } = state;
    const p = renderer.toWorld(pointer.x, pointer.y);
    if (tool.kind === 'paint') {
      world.paint(p.x, p.y, brush, tool.tile!);
      renderer.recolor(p.x - brush - 1, p.y - brush - 1, p.x + brush + 1, p.y + brush + 1);
    }
  }

  // ---- Crónica ----
  /** Posición de la capital de un reino, si la tiene. */
  function kingdoms_cap(k: number): [number, number] | null {
    const info = state.world.kingdom_info(k);
    return info.length && info[3] >= 0 ? villagePos(info[3]) : null;
  }

  function villagePos(id: number): [number, number] {
    const v = views.villages();
    return [v[id * VS], v[id * VS + 1]];
  }

  let lastSpectate = 0;
  let viewAt = 0;
  let lastNukeAt = -1e9;
  let lastTour = 0;

  function processEvents() {
    const n = state.world.event_count();
    if (n === 0) return;
    const ev = Array.from(views.events());
    state.world.events_clear();
    const villages = views.villages();
    const kingdoms = views.kingdoms();
    for (let i = 0; i < ev.length; i += 4) {
      const [kind, tick, a, b] = [ev[i], ev[i + 1], ev[i + 2], ev[i + 3]];
      const y = Math.floor(tick / 800) + 1;
      const strong = (t: string) => `<b>${t}</b>`;
      let html = '';
      let kingdom = 0;
      let at: [number, number] = [MAP / 2, MAP / 2];
      if (kind === 7 || kind === 8) {
        kingdom = a;
        const cap = kingdoms[a * KS + 3];
        if (cap >= 0) at = villagePos(cap);
        html =
          kind === 7
            ? `El reino de ${strong(kingdomName(a))} declara la guerra al reino de ${strong(kingdomName(b))}.`
            : `${strong(kingdomName(a))} y ${strong(kingdomName(b))} firman la paz.`;
      } else if (kind === 14) {
        kingdom = a;
        const cap = kingdoms[a * KS + 3];
        if (cap >= 0) at = villagePos(cap);
        const rey = state.world.kingdom_leader(a);
        html =
          b === 1
            ? `Golpe de estado en ${strong(kingdomName(a))}: ${strong(rey)} toma el poder.`
            : b === 2
              ? `Crisis de sucesión en ${strong(kingdomName(a))}: ${strong(rey)} reclama el trono.`
              : b === 3
                ? `Protestas masivas en ${strong(kingdomName(a))}: el pueblo exige un cambio.`
                : b === 4
                  ? `El pueblo derriba al gobierno de ${strong(kingdomName(a))}: ${strong(rey)} llega con reformas.`
                  : b === 5
                    ? `El ejército de ${strong(kingdomName(a))} reprime una revuelta con sangre.`
                    : b === 6
                      ? `Revuelta armada en ${strong(kingdomName(a))}: las provincias se alzan en guerra civil.`
                      : `${strong(rey)} sube al trono de ${strong(kingdomName(a))}.`;
      } else if (kind === 15) {
        const type = b & 255;
        const kq = type === 6 || type === 7 || type === 8;
        const glob = type === 1 || type === 12 || type === 13;
        kingdom = glob ? 0 : kq ? a : villages[a * VS + 2];
        if (kq) {
          const cap = kingdoms[a * KS + 3];
          if (cap >= 0) at = villagePos(cap);
        } else if (!glob) at = villagePos(a);
        const vn = strong(villageName(a));
        const epi = ['La peste negra', 'El cólera', 'La viruela', 'Una gripe', 'El tifus'][(b >> 8) & 7] ?? 'Una epidemia';
        const ore = ['', '', 'piedra', 'cobre', 'hierro', 'carbón'][(b >> 8) & 7] ?? 'mineral';
        html =
          type === 12
            ? `Las crecidas de primavera desbordan los ríos y anegan ${(b >> 8) & 255} aldeas.`
            : type === 13
              ? 'Los ríos vuelven a su cauce y dejan la tierra más fértil.'
              : type === 0
            ? `${epi} brota en ${vn}.`
            : type === 6
              ? `${strong(kingdomName(a))} cierra sus fronteras: cuarentena por la epidemia.`
              : type === 7
                ? `${strong(kingdomName(a))} levanta la cuarentena.`
                : type === 8
                  ? `${strong(kingdomName(a))} desarrolla una vacuna: su población queda inmunizada.`
                  : type === 9
                    ? `Un huracán azota ${vn}.`
                    : type === 10
                      ? `Un incendio forestal amenaza ${vn}.`
                      : type === 11
                        ? `Se forma un huracán en el mar rumbo a ${vn}.`
                        : type === 1
              ? 'Termina la epidemia: los supervivientes quedan inmunes.'
              : type === 2
                ? `Un terremoto sacude ${vn}.`
                : type === 3
                  ? `Se descubre una veta de ${ore} cerca de ${vn}.`
                  : type === 4
                    ? `Una plaga de langostas arrasa los campos de ${vn}.`
                    : `Cosecha excelente en el reino de ${strong(kingdomName(kingdom))}.`;
      } else if (kind === 13) {
        // Los dos reinos van empaquetados: a en los 16 bits bajos, b en los altos.
        const ka = a & 0xffff;
        const kb = a >>> 16;
        kingdom = ka;
        const cap = kingdoms[ka * KS + 3];
        if (cap >= 0) at = villagePos(cap);
        const n1 = strong(kingdomName(ka));
        const n2 = strong(kingdomName(kb));
        html =
          b === 1
            ? `Libre comercio entre ${n1} y ${n2}.`
            : b === 2
              ? `${n1} y ${n2} forman una unión aduanera.`
              : b === 3
                ? `${n1} impone un embargo comercial a ${n2}.`
                : b === 4
                  ? `${n1} impone aranceles a ${n2}.`
                  : b === 5
                    ? `${n1} y ${n2} firman un pacto de no agresión.`
                    : b === 6
                      ? `${n1} rompe su pacto de no agresión con ${n2}: traición.`
                      : b === 7
                        ? `Caduca el pacto de no agresión entre ${n1} y ${n2}.`
                        : `${n1} deja de pagar su deuda con ${n2}: impago.`;
      } else if (kind === 17) {
        kingdom = a;
        const why = b & 255;
        const other = why === 20 ? (b >> 16) & 255 : (b >> 8) & 255;
        const cap = kingdoms[a * KS + 3];
        if (cap >= 0) at = villagePos(cap);
        const na = strong(kingdomName(a));
        const nb = strong(kingdomName(other));
        html =
          why === 1
            ? `${na} responde al embargo de ${nb}: la guerra es inevitable.`
            : why === 2
              ? `Los aranceles de ${nb} agotan la paciencia de ${na}.`
              : why === 3
                ? `Atentado en el reino de ${na}: culpan a ${nb}.`
                : why === 4
                  ? `${na} proclama una guerra santa contra la fe de ${nb}.`
                  : why === 5
                    ? `${na} ambiciona las tierras de ${nb}.`
                    : why === 6
                      ? `${na} reclama por la deuda impagada de ${nb}.`
                      : why === 7
                        ? `${na} capitula ante ${nb} y cede sus pueblos fronterizos.`
                        : why === 9
                          ? `Batalla decisiva: cae un pueblo en manos de ${nb}.`
                          : why === 10
                            ? `${na} se atrinchera y espera a ${nb}.`
                            : why === 12
                              ? `${na} lanza una ofensiva relámpago contra ${nb}.`
                              : why === 13
                                ? `${na} marcha sobre la capital de ${nb}.`
                                : why === 14
                                  ? `${na} abre una guerra de guerrillas contra ${nb}.`
                                  : why === 15
                                  ? `${na} captura a un espía de ${nb}: incidente diplomático.`
                                  : why === 16
                                    ? `Batalla naval: la flota de ${na} destroza a la de ${nb}.`
                                    : why === 17
                                      ? `${na} desembarca y toma un puerto de ${nb}.`
                                      : why === 18
                                        ? `${na} bloquea los puertos de ${nb}.`
                                        : why === 20
                                          ? `Se destapa que el atentado en ${na} no fue de ${strong(kingdomName((b >> 8) & 255))} sino de ${nb}: falsa bandera.`
                                          : why === 22
                                            ? `${na} nombra general a ${strong(state.world.kingdom_general(a))} (${['audaz', 'cauto', 'estratega', 'carismático'][(b >> 8) & 3]}).`
                                            : why === 23
                                              ? `El general de ${na} cae en combate.`
                                              : why === 24
                                                ? `El ejército de ${na} se queda sin suministros frente a ${nb}: deserciones y hambre.`
                                                : why === 25
                                                  ? `Cisma religioso: ${na} rompe con la fe de ${nb} y funda su propia iglesia.`
                                                  : why === 26
                                                    ? `${na} codicia los pozos de petróleo de ${nb} y exige que se los cedan.`
                                                    : why === 27
                                                      ? `${na} y ${nb} chocan por sus colonias en el espacio.`
                                                      : why === 28
                                                        ? `Una aldea de ${nb} se rinde por hambre ante ${na} tras un largo asedio.`
                                                        : why === 29
                                                          ? `El ejército de ${na} queda hundido y se repliega ante ${nb}.`
                                                          : why === 30
                                                            ? `¡Guerra civil! ${na} se alza en armas contra el gobierno de ${nb}.`
                                                            : `${na} entra en la guerra contra ${nb} en apoyo de sus aliados.`;
      } else if (kind === 30) {
        // Espacio: satélites, escudo antimisil y misiles interceptados.
        if ((b >>> 31) === 1) {
          const ta = a & 0xffff;
          const la = a >>> 16;
          at = [b & 0x7fff, (b >>> 16) & 0x7fff];
          kingdom = ta;
          renderer.addBlast(at[0], at[1], false);
          html = `El escudo antimisil de ${strong(kingdomName(ta))} intercepta el misil de ${strong(kingdomName(la))} en pleno vuelo.`;
        } else {
          kingdom = a;
          const cap = kingdoms[a * KS + 3];
          if (cap >= 0) at = villagePos(cap);
          const kn = strong(kingdomName(a));
          const SAT = ['de reconocimiento', 'de alerta temprana', 'de comunicaciones'];
          const code = b & 255;
          html =
            code === 0
              ? `${kn} lanza un satélite ${SAT[(b >> 8) & 3] ?? ''}.`
              : code === 1
                ? `${kn} destruye un satélite ${SAT[(b >> 8) & 3] ?? ''} de ${strong(kingdomName((b >> 16) & 255))}: guerra espacial.`
                : `${kn} despliega un nuevo escudo antimisil.`;
        }
      } else if (kind === 31) {
        const code = b & 255;
        if (code === 2) {
          kingdom = villages[a * VS + 2];
          at = villagePos(a);
          html = `${b >>> 8} refugiados huyen de ${strong(villageName(a))}: la zona se vacía.`;
        } else {
          kingdom = a;
          const cap = kingdoms[a * KS + 3];
          if (cap >= 0) at = villagePos(cap);
          const kn = strong(kingdomName(a));
          html =
            code === 0
              ? `Elecciones en ${kn}: gana el partido ${state.world.party_name((b >> 8) & 3).toLowerCase()}.`
              : code === 1
                ? `Huelga general en ${kn}: la industria se paraliza.`
                : code === 4
                  ? `Asesinato en ${kn}: el gobernante muere víctima de una conjura.`
                  : code === 5
                    ? `Golpe de Estado en ${kn}: un ministro toma el poder.`
                    : `${kn} se proclama república.`;
        }
      } else if (kind === 32) {
        // Consejo mundial.
        const code = b & 255;
        const yes = (b >> 8) & 255;
        const no = (b >> 16) & 255;
        if (code === 0) {
          kingdom = a;
          html = `El consejo mundial sanciona a ${strong(kingdomName(a))} (${yes} votos a favor, ${no} en contra): embargos y pérdida de apoyo.`;
        } else if (code === 1) {
          kingdom = a & 0xffff;
          html = `El consejo mundial impone la paz entre ${strong(kingdomName(a & 0xffff))} y ${strong(kingdomName(a >>> 16))}.`;
        } else {
          kingdom = 0;
          html = `Tratado de desarme del consejo mundial (${yes} a favor, ${no} en contra): las potencias nucleares reducen sus arsenales.`;
        }
        if (kingdom) {
          const cap = kingdoms[kingdom * KS + 3];
          if (cap >= 0) at = villagePos(cap);
        }
      } else if (kind === 33) {
        const code = b & 255;
        if (code === 1) {
          at = [a & 0xffff, a >>> 16];
          kingdom = 0;
          html = 'Se descubre un nuevo yacimiento de petróleo.';
        } else {
          kingdom = a;
          const cap = kingdoms[a * KS + 3];
          if (cap >= 0) at = villagePos(cap);
          const kn = strong(kingdomName(a));
          html = code === 0 ? `Crisis energética en ${kn}: falta energía y sube el malestar.` : code === 2 ? `Se agota un pozo de petróleo de ${kn}.` : `${kn} invierte en energías renovables.`;
        }
      } else if (kind === 34) {
        // Exploración: b = 0 descubre un continente, 1 funda una colonia de ultramar; el continente va en b >> 8.
        const cont = b >> 8;
        const cn = strong(state.world.continent_name_of(cont));
        kingdom = a;
        const ci = Array.from(state.world.continents_info());
        for (let q = 0; q < ci.length; q += 4) if (ci[q] === cont) at = [ci[q + 1], ci[q + 2]];
        html = (b & 255) === 0 ? `${strong(kingdomName(a))} descubre ${cn}.` : `${strong(kingdomName(a))} funda una colonia en ${cn}, al otro lado del mar.`;
      } else if (kind === 35) {
        // Carrera espacial: b = 0 primer alunizaje, 1 primer humano en Marte.
        const code = b & 255;
        kingdom = a;
        const kn = strong(kingdomName(a));
        const cap = kingdoms[a * KS + 3];
        if (cap >= 0) at = villagePos(cap);
        html = code === 0 ? `¡${kn} pisa la Luna! Es el primer reino en llegar.` : `¡${kn} planta su bandera en Marte! Un hito para toda la humanidad.`;
        ui.announce({ kind: 'space', icon: 'star', title: code === 0 ? '¡ALUNIZAJE!' : '¡LLEGADA A MARTE!', html: `${ui.kingdomTag(a)} <span>${code === 0 ? 'pisa la Luna' : 'llega a Marte'}</span>` });
      } else if (kind === 37) {
        const st = b & 255;
        kingdom = a;
        const cap = kingdoms[a * KS + 3];
        if (cap >= 0) at = villagePos(cap);
        html = st === 1 ? `Misión cumplida: tu fe crece gracias a ${strong(kingdomName(a))}.` : `Misión fallida en ${strong(kingdomName(a))}.`;
        if (st === 1) ui.toast('Misión cumplida · fe recompensada');
      } else if (kind === 36) {
        const line = state.world.figure_line(b >> 8).split('\t');
        kingdom = a;
        const cap = kingdoms[a * KS + 3];
        if (cap >= 0) at = villagePos(cap);
        html = `${strong(state.world.figure_kind_name(Number(line[0])))} ${line[2] ?? ''} de ${strong(kingdomName(a))}: ${line[3] ?? ''}.`;
      } else if (kind === 26) {
        // Incursión aérea: a = atacante, b = aldea objetivo (| civil << 24).
        const target = b & 0xffffff;
        const civil = ((b >>> 24) & 1) === 1;
        const planes = b >>> 25;
        kingdom = a;
        at = villagePos(target);
        // Los aviones se dibujan desde el simulador (salen de su base, bombardean y regresan).
        html = civil ? `${planes} bombarderos de ${strong(kingdomName(a))} se dirigen a la ciudad de ${strong(villageName(target))}.` : `${planes} aviones de ${strong(kingdomName(a))} salen a bombardear las posiciones de ${strong(villageName(target))}.`;
      } else if (kind === 27) {
        lastNukeAt = performance.now();
        // Misil nuclear: a = lanzador | objetivo << 16, b = coordenadas del blanco.
        const la = a & 0xffff;
        const ta = a >>> 16;
        kingdom = la;
        at = [b & 0xffff, b >>> 16];
        html = `¡MISIL NUCLEAR! ${strong(kingdomName(la))} lanza una bomba atómica contra ${strong(kingdomName(ta))}.`;
        state.speed = 1;
        state.paused = false;
        ui.sync();
        fly = { x: at[0], y: at[1], zoom: 3.4 * dpr() };
        ui.announce({ kind: 'nuke', icon: 'skull', title: '¡ALERTA NUCLEAR!', html: `${ui.kingdomTag(la)} <span>lanza un misil atómico contra</span> ${ui.kingdomTag(ta)}` });
      } else if (kind === 28) {
        const big = (a & 255) === 1;
        const launcher = a >>> 8;
        at = [b & 0xffff, b >>> 16];
        kingdom = big && launcher !== 0xffffff && launcher < 60000 ? launcher : 0;
        renderer.addBlast(at[0], at[1], big);
        if (big) {
          fly = { x: at[0], y: at[1], zoom: 3.0 * dpr() };
          ui.announce({ kind: 'nuke', icon: 'skull', title: '¡EXPLOSIÓN NUCLEAR!', html: '<span>La región queda arrasada e inhabitable</span>' });
          html = launcher < 60000 && launcher !== 0xffffff ? `Explosión nuclear: ${strong(kingdomName(launcher))} arrasa la región. Quedará inhabitable.` : 'Explosión nuclear: la región queda arrasada e inhabitable.';
        } else html = 'Un bombardeo arrasa la zona.';
      } else if (kind === 29) {
        kingdom = a;
        const cap = kingdoms[a * KS + 3];
        if (cap >= 0) at = villagePos(cap);
        const kn = strong(kingdomName(a));
        html =
          b === 0
            ? `${kn} se adhiere a la Convención de guerra: no bombardeará civiles.`
            : b === 1
              ? `${kn} firma el tratado de no proliferación nuclear.`
              : b === 2
                ? `${kn} viola la Convención de guerra: ¡bombardeo de civiles!`
                : `${kn} rompe el tratado nuclear y paga con su reputación.`;
      } else if (kind === 18) {
        kingdom = a;
        const cap = kingdoms[a * KS + 3];
        if (cap >= 0) at = villagePos(cap);
        const t = TECHS[b & 15];
        const lvl = (b >> 4) & 15;
        const nm = strong(t?.lvls[lvl - 1] ?? t?.name ?? '');
        html = (b >> 8) & 1 ? `${strong(kingdomName(a))} es el primer reino del mundo en dominar ${nm} (${t?.name.toLowerCase()} ${lvl}).` : `${strong(kingdomName(a))} domina ${nm} (${t?.name.toLowerCase()} ${lvl}).`;
      } else if (kind === 20) {
        kingdom = a;
        const cap = kingdoms[a * KS + 3];
        if (cap >= 0) at = villagePos(cap);
        html = `En ${strong(kingdomName(a))} nace una cultura mestiza: ${strong(state.world.culture_name(b))}.`;
      } else if (kind === 21) {
        kingdom = 0;
        html = `Escenario «${state.world.scenario_name(a)}»: ${b ? 'cumplido' : 'fracasado'}.`;
      } else if (kind === 22) {
        kingdom = 0;
        const phase = state.world.climate_name(a).toLowerCase();
        if ((b & 255) === 2) {
          at = [(b >> 8) & 4095, (b >> 20) & 4095];
          html = 'Un volcán entra en erupción: lava, ceniza y un largo invierno.';
        } else html = b ? `Comienza ${phase}.` : `Termina ${phase}.`;
      } else if (kind === 16) {
        const good = (GOODS[a] ?? 'material').toLowerCase();
        if (b <= 1) {
          html = b === 0 ? `Revienta la burbuja del ${strong(good)}: el precio se desploma y muchos pierden ahorros.` : `Fiebre especuladora: el precio del ${strong(good)} se dispara.`;
        } else if (b === 2) {
          kingdom = villages[a * VS + 2];
          at = villagePos(a);
          html = `Huelga del gremio en ${strong(villageName(a))}: el taller y los impuestos se paralizan.`;
        } else if (b >= 12) {
          kingdom = a;
          const cap = kingdoms[a * KS + 3];
          if (cap >= 0) at = villagePos(cap);
          const kn = strong(kingdomName(a));
          html =
            b <= 15
              ? `${kn} se hace con el monopolio mundial de ${state.world.luxury_name(b - 12).toLowerCase()}.`
              : b === 16
                ? `${kn} funda una compañía comercial: ${strong(state.world.kingdom_company(a))}.`
                : b === 17
                  ? `Piratas asaltan las rutas marítimas de ${kn}.`
                  : `La quiebra de un socio arrastra la hacienda de ${kn}.`;
        } else {
          kingdom = a;
          const cap = kingdoms[a * KS + 3];
          if (cap >= 0) at = villagePos(cap);
          const kn = strong(kingdomName(a));
          html =
            b === 3
              ? `${kn} contrata mercenarios para la guerra.`
              : b === 4
                ? `Motín de mercenarios en ${kn}: sin paga, saquean y se marchan.`
                : b === 5
                  ? `${kn} adopta el patrón oro: ya no puede imprimir dinero.`
                  : b === 11
                    ? `${kn} adopta el patrón plata: ya no puede imprimir dinero.`
                    : b === 6
                      ? `El banco central de ${kn} sube los tipos de interés.`
                      : b === 10
                        ? `El banco central de ${kn} baja los tipos de interés.`
                        : b === 7
                          ? `${kn} fija un precio máximo a la comida.`
                          : b === 8
                            ? `${kn} levanta el precio máximo de la comida.`
                            : `${kn} subvenciona la comida para evitar el hambre.`;
        }
      } else if (kind === 12) {
        kingdom = a;
        const cap = kingdoms[a * KS + 3];
        if (cap >= 0) at = villagePos(cap);
        html =
          b === 0
            ? `Hiperinflación: la moneda del reino de ${strong(kingdomName(a))} se hunde.`
            : b === 1
              ? `La moneda del reino de ${strong(kingdomName(a))} se recupera.`
              : b === 3
                ? `Bancarrota del reino de ${strong(kingdomName(a))}: se anulan las deudas, los ahorros se esfuman y la moneda se redenomina.`
                : `El reino de ${strong(kingdomName(a))} imprime dinero para financiar la guerra.`;
      } else if (kind === 11) {
        kingdom = villages[a * VS + 2];
        at = villagePos(a);
        html = `${strong(villageName(a))} se independiza del reino de ${strong(kingdomName(b))}.`;
      } else if (kind === 10) {
        kingdom = 0;
        html = a === 1 ? 'Sequía: las lluvias no llegan y las cosechas se pierden.' : 'Vuelven las lluvias: termina la sequía.';
      } else if (kind === 9) {
        kingdom = b;
        at = villagePos(a);
        html = `${strong(villageName(a))} cae en manos del reino de ${strong(kingdomName(b))}.`;
      } else if (kind === 1 || kind === 4 || kind === 6) {
        kingdom = a;
        const cap = kingdoms[a * KS + 3];
        if (cap >= 0) at = villagePos(cap);
        if (kind === 1) html = `Se funda el reino de ${strong(kingdomName(a))}.`;
        else if (kind === 4) html = `El reino de ${strong(kingdomName(a))} ha caído.`;
        else html = `El reino de ${strong(kingdomName(a))} entra en la Edad de ${strong(AGE_NAMES[b] ?? '')}.`;
      } else {
        kingdom = villages[a * VS + 2];
        at = villagePos(a);
        const name = strong(villageName(a));
        if (kind === 2) html = `${name} se convierte en ciudad del reino de ${kingdomName(kingdom)}.`;
        else if (kind === 3) html = `${name} queda despoblada.`;
        else if (kind === 5) html = `Hambruna en ${name}.`;
      }
      const CAT_OF: Record<number, string> = { 1: 'kingdom', 2: 'city', 3: 'village', 4: 'fall', 5: 'famine', 6: 'age', 7: 'war', 8: 'peace', 9: 'conquest', 10: 'weather', 11: 'independence', 12: 'money', 13: 'treaty', 14: 'leader', 15: 'disaster', 16: 'finance', 17: 'conflict', 30: 'space', 31: 'society', 32: 'council', 33: 'energy', 26: 'conflict', 27: 'nuke', 28: 'nuke', 29: 'treaty', 18: 'tech', 20: 'culture', 21: 'scenario', 22: 'climate', 34: 'tech', 35: 'space', 36: 'leader', 37: 'scenario' };
      const cat = CAT_OF[kind] ?? 'kingdom';
      const involved = kind === 7 || kind === 8 ? [a, b] : kind === 9 ? [b] : kind === 11 ? [kingdom, b] : kind === 13 ? [a & 0xffff, a >>> 16] : kind === 15 ? (((b & 255) === 1 || (b & 255) >= 12) ? [] : [kingdom]) : kind === 16 ? (b <= 1 ? [] : [kingdom]) : kind === 32 ? (((b & 255) === 1) ? [a & 0xffff, a >>> 16] : [a]) : kind === 33 ? ((b & 255) === 1 ? [] : [a]) : kind === 30 ? ((b >>> 31) === 1 ? [a & 0xffff, a >>> 16] : [a]) : kind === 17 ? [a, (b & 255) === 20 ? (b >> 16) & 255 : (b >> 8) & 255] : kind === 10 || kind === 21 || kind === 22 || kind === 28 ? [] : kind === 34 || kind === 35 || kind === 36 || kind === 37 ? [a] : kind === 27 ? [a & 0xffff, a >>> 16] : [kingdom];
      // Modo espectador: la cámara vuela sola a los sucesos grandes (con una pausa entre uno y otro).
      if (state.spectator && html && (at[0] || at[1]) && [4, 7, 9, 11, 26, 27, 28, 30, 35].includes(kind) && performance.now() - lastSpectate > 5500) {
        lastSpectate = performance.now();
        fly = { x: at[0], y: at[1], zoom: clampZoom((kind === 27 || kind === 28 ? 3.2 : kind === 9 ? 5 : 3.6) * dpr()) };
      }
      if (html) {
        ui.pushChronicle({ cat, year: y, html, kingdom, x: at[0], y: at[1] });
        ui.notify({ cat, html, x: at[0], y: at[1], year: y, kingdoms: involved });
      }
      if (!state.bigAlerts) {
        // Los avisos grandes están desactivados: basta con la notificación y el historial.
      } else if (kind === 10) {
        if (a === 1) {
          ui.announce({
            kind: 'weather',
            icon: 'sun',
            title: '¡SEQUÍA!',
            html: '<span>Las lluvias no llegan:</span> mala cosecha y hambre',
          });
        } else {
          ui.toast('Vuelven las lluvias');
        }
      } else if (kind === 7) {
        ui.announce({
          kind: 'war',
          icon: 'sword',
          title: '¡GUERRA!',
          html: `${ui.kingdomTag(a)} <span>declara la guerra a</span> ${ui.kingdomTag(b)}`,
        });
      } else if (kind === 8) {
        ui.announce({
          kind: 'peace',
          icon: 'target',
          title: '¡PAZ!',
          html: `${ui.kingdomTag(a)} <span>y</span> ${ui.kingdomTag(b)} <span>firman la paz</span>`,
        });
      } else if (kind === 9) {
        ui.announce({
          kind: 'conquest',
          icon: 'crown',
          title: '¡CONQUISTA!',
          html: `${ui.kingdomTag(b)} <span>conquista</span> <b>${villageName(a)}</b>`,
        });
      } else if (kind === 4) {
        ui.announce({
          kind: 'fall',
          icon: 'x',
          title: '¡CAE UN REINO!',
          html: `${ui.kingdomTag(a)} <span>desaparece del mapa</span>`,
        });
      }
    }
  }

  // ---- Bucle ----
  let last = performance.now();
  let acc = 0;
  let msPerTick = 0;
  let fps = 60;
  let uiTimer = 1000;

  function frame(now: number) {
    const dtMs = Math.min(now - last, 100);
    last = now;
    const dt = dtMs / 1000;
    fps = fps * 0.92 + (1000 / Math.max(dtMs, 1)) * 0.08;

    const pan = (320 * dt * dpr()) / cam.zoom;
    if (keys.has('w') || keys.has('arrowup')) cam.y -= pan;
    if (keys.has('s') || keys.has('arrowdown')) cam.y += pan;
    if (keys.has('a') || keys.has('arrowleft')) cam.x -= pan;
    if (keys.has('d') || keys.has('arrowright')) cam.x += pan;

    if (Math.abs(Math.log(zoomTarget / cam.zoom)) > 0.002) {
      const before = renderer.toWorld(zoomAnchor.x, zoomAnchor.y);
      cam.zoom *= Math.pow(zoomTarget / cam.zoom, 1 - Math.exp(-dt * 16));
      const after = renderer.toWorld(zoomAnchor.x, zoomAnchor.y);
      cam.x += before.x - after.x;
      cam.y += before.y - after.y;
    }

    if (fly) {
      const k = 1 - Math.exp(-dt * 8);
      cam.x += (fly.x - cam.x) * k;
      cam.y += (fly.y - cam.y) * k;
      cam.zoom *= Math.pow(fly.zoom / cam.zoom, k);
      zoomTarget = cam.zoom;
      if (Math.abs(fly.x - cam.x) < 0.05 && Math.abs(fly.y - cam.y) < 0.05 && Math.abs(fly.zoom / cam.zoom - 1) < 0.01) fly = null;
    }

    applyTool();

    if (!state.paused) {
      acc += dt * BASE_TPS * state.speed;
      const want = Math.min(Math.floor(acc), MAX_TICKS_PER_FRAME);
      acc = Math.min(acc - want, 1);
      if (want > 0) {
        // Presupuesto de tiempo: el simulador nunca ocupa más de SIM_BUDGET_MS del fotograma. Si el mundo es
        // pesado, la partida va más lenta de lo pedido, pero la imagen sigue fluida.
        // A velocidades altas se cede más tiempo al simulador (a costa de algo de fluidez) para que x20 y x50 vayan de verdad rápido.
        const budget = state.speed >= 100 ? 20 : state.speed >= 25 ? 12 : state.speed >= 5 ? 7 : SIM_BUDGET_MS;
        const start = performance.now();
        let done = 0;
        while (done < want) {
          const left = budget - (performance.now() - start);
          if (left <= 0 && done > 0) break;
          const chunk = Math.max(1, Math.min(want - done, Math.floor(left / Math.max(msPerTick, 0.05))));
          const t0 = performance.now();
          state.world.step(chunk);
          msPerTick = msPerTick * 0.85 + ((performance.now() - t0) / chunk) * 0.15;
          done += chunk;
        }
      }
    }

    processEvents();
    // Espectador sin sucesos nuevos: visita la guerra más grande cada pocos segundos.
    if (state.spectator && !fly && now - lastSpectate > 20000 && now - lastTour > 20000) {
      lastTour = now;
      const wars = state.world.wars_info();
      if (wars.length >= 3) {
        const cap = kingdoms_cap(wars[0]);
        if (cap) fly = { x: cap[0], y: cap[1], zoom: clampZoom(2.4 * dpr()) };
      }
    }
    renderer.draw(now);

    // La simulación solo mueve a conciencia a quien se ve: se le pasa el rectángulo visible (con margen).
    if (now - viewAt > 200) {
      viewAt = now;
      const hw = canvas.width / 2 / cam.zoom;
      const hh = canvas.height / 2 / cam.zoom;
      state.world.set_view(cam.x - hw * 1.35, cam.y - hh * 1.35, cam.x + hw * 1.35, cam.y + hh * 1.35);
    }
    uiTimer += dtMs;
    if (uiTimer > 250) {
      uiTimer = 0;
      ui.refresh();
      perf.textContent = `${fps.toFixed(0)} FPS · ${msPerTick.toFixed(2)} ms/tick · año ${year()}`;
    }
    requestAnimationFrame(frame);
  }

  const perf = document.createElement('div');
  perf.id = 'perf';
  document.getElementById('ui')!.append(perf);

  ui.refresh();
  requestAnimationFrame(frame);

  // Si hay partida guardada se retoma sola; el juego se autoguarda cada minuto y al ocultar la pestaña.
  // Ánimo del mundo para la música, logros y estadísticas: unas pocas veces por segundo, no en cada fotograma.
  let lastSample = 0;
  setInterval(() => {
    const w = state.world;
    const wars = w.wars_info().length / 3;
    const nuclear = w.missiles_info().length > 0 || performance.now() - lastNukeAt < 45_000;
    const wi = w.weather_info();
    ambient.update({ wars, nuclear, rain: wi[1], winter: wi[0] === 3, speed: state.speed });
    for (const a of checkAchievements()) ui.toast(`Logro desbloqueado: ${a.title} — ${a.desc}`);
    const tc = w.tick_count();
    if (tc - lastSample >= 400) {
      lastSample = tc;
      const cc = w.climate_change_info();
      ui.pushSample({ pop: w.count(), villages: Number(document.getElementById('s-vil')?.textContent?.replace(/\D/g, '') || 0), kingdoms: aliveKingdoms(), pollution: cc[0], warming: cc[1], nukes: cc[3], wars });
    }
  }, 1000);
  const tutorial = new Tutorial();
  window.addEventListener('numen:tutorial', () => tutorial.start());
  setTimeout(() => tutorial.maybeStart(), 1800);

  {
    let fresh = false;
    try {
      fresh = localStorage.getItem('numen.fresh') === '1';
      localStorage.removeItem('numen.fresh');
    } catch {
      // sin almacenamiento
    }
    if (!fresh) void loadGame(true);
  }
  setInterval(() => void saveGame(false), 60_000);
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) void saveGame(false);
  });
}

main();

if (import.meta.env.DEV) {
  Object.defineProperty(window, '__w', { get: () => state.world, configurable: true });
  (window as unknown as { __s: unknown }).__s = { state, views, VS };
}
