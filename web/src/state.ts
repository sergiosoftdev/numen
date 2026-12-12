import type { InitOutput, World } from './pkg/numen_sim.js';

/** Tamaños de mundo disponibles (lado en tiles). 1024 ya admite más de 100.000 habitantes; 2048 es el tamaño por defecto. */
export const MAP_SIZES = [512, 1024, 2048] as const;

function readMapSize(): number {
  try {
    const v = Number(localStorage.getItem('numen.mapSize'));
    if ((MAP_SIZES as readonly number[]).includes(v)) return v;
  } catch {
    // sin almacenamiento: tamaño por defecto
  }
  return 2048;
}

/** Lado del mundo de esta sesión. Cambiarlo exige recargar la página, porque todos los buffers dependen de él. */
export const MAP = readMapSize();

/** Cambia el tamaño del mundo y recarga; `fresh` evita abrir la partida guardada (mundo nuevo). */
export function switchMap(size: number, fresh: boolean) {
  try {
    localStorage.setItem('numen.mapSize', String(size));
    if (fresh) localStorage.setItem('numen.fresh', '1');
  } catch {
    // sin almacenamiento: no se puede cambiar de tamaño
  }
  location.reload();
}
/** Campos por aldea en el buffer: x, y, reino, población, nivel, viva, edad, fuerza. */
export const VS = 8;
/** Campos por reino: viva, población, aldeas, capital, edad, fuerza, en guerra, soldados, poder militar. */
export const KS = 9;
/** Bienes del comercio, en el orden de Rust, con su precio de referencia. */
export const GOODS = ['Comida', 'Madera', 'Piedra', 'Cobre', 'Hierro', 'Carbón', 'Herramientas', 'Armas'] as const;
export const BASE_PRICE = [1.0, 1.2, 1.5, 3.5, 4.5, 2.5, 9.0, 14.0] as const;
export const RELIGIONS = ['Culto del Sol', 'Fe de los Ríos', 'Orden de la Montaña', 'Círculo del Bosque', 'Hijos de la Luna', 'Credo del Hierro', 'Pacto de la Tierra', 'Los Vigilantes'] as const;
export const COINS = ['Corona', 'Marco', 'Libra', 'Dracma', 'Florín', 'Denario', 'Sestercio', 'Talento', 'Ducado', 'Real'] as const;
export const CHARACTERS = ['Belicista', 'Mercantil', 'Aislacionista', 'Expansionista'] as const;
export const POLICIES = ['Equilibrada', 'Imprime dinero', 'Sube impuestos', 'Vende reservas', 'Austeridad', 'Pide prestado', 'Emite bonos'] as const;
export const POLICY_COLORS = ['#a9b2c0', '#ff6b5b', '#ffb347', '#4fd8c6', '#7fb8ff', '#c77dff', '#ffd166'] as const;
export const TREATIES = ['', 'Libre comercio', 'Unión aduanera', 'Embargo', 'Aranceles', 'Pacto de no agresión'] as const;
export const LEVELS = ['Aldea', 'Pueblo', 'Ciudad'] as const;
export const AGE_NAMES = ['Piedra', 'Bronce', 'Hierro', 'Acero'] as const;
export const AGE_COLORS = ['#b3aca4', '#e8935a', '#a9bdd6', '#67e8f9'] as const;

/** Recursos del suelo, en el mismo orden que los stocks de Rust. */
export const RES = [
  { id: 'wood', name: 'Madera', color: '#c69a62' },
  { id: 'stone', name: 'Piedra', color: '#bcc0c8' },
  { id: 'copper', name: 'Cobre', color: '#e8803a' },
  { id: 'iron', name: 'Hierro', color: '#8fb0d8' },
  { id: 'coal', name: 'Carbón', color: '#7a7a8a' },
] as const;

export const Tile = { DeepWater: 0, Water: 1, Sand: 2, Grass: 3, Forest: 4, Mountain: 5 } as const;

export type ToolKind = 'inspect' | 'paint' | 'spawn' | 'smite' | 'miracle' | 'divine';

export interface Tool {
  id: string;
  label: string;
  kind: ToolKind;
  tile?: number;
  icon: string;
  color: string;
  tip: string;
  group: ToolGroup;
  /** Humanos que crea cada clic (herramientas de vida). */
  count?: number;
  /** Fe que cuesta cada uso. */
  cost?: number;
  /** Poder divino (código del simulador). */
  power?: number;
}

/** Técnicas: nombre, color y nombre de cada nivel (1 a 5). */
export const TECHS = [
  { name: 'Agricultura', color: '#8ee08a', lvls: ['Arado', 'Rotación de cultivos', 'Regadío', 'Fertilizantes', 'Mecanización'] },
  { name: 'Metalurgia', color: '#ffa23d', lvls: ['Bronce forjado', 'Hierro', 'Acero', 'Altos hornos', 'Aleaciones'] },
  { name: 'Navegación', color: '#7fb8ff', lvls: ['Barcas de vela', 'Carabelas', 'Brújula', 'Galeones', 'Fragatas'] },
  { name: 'Pólvora', color: '#ff6b5b', lvls: ['Pólvora negra', 'Arcabuces', 'Cañones', 'Mosquetes', 'Artillería'] },
  { name: 'Imprenta', color: '#e6c1ff', lvls: ['Escritura', 'Imprenta', 'Prensa de tipos', 'Periódicos', 'Enciclopedias'] },
  { name: 'Aviación', color: '#9fd3ff', lvls: ['Globos', 'Biplanos', 'Cazas', 'Bombarderos', 'Reactores'] },
  { name: 'Energía atómica', color: '#b6f26b', lvls: ['Fisión', 'Reactores', 'Bomba atómica', 'Bomba de hidrógeno', 'Misiles intercontinentales'] },
  { name: 'Espacial', color: '#9ab8ff', lvls: ['Satélites', 'Escudo antimisil', 'Antisatélites', 'Estación orbital', 'Colonias lunares'] },
] as const;

export type ToolGroup = 'look' | 'land' | 'life' | 'power';

/** Categorías de la barra inferior: cada una abre su propio cajón de herramientas. */
export const GROUPS: { id: ToolGroup; label: string; icon: string; color: string; tip: string }[] = [
  { id: 'look', label: 'Mirar', icon: 'eye', color: '#cbd5e1', tip: 'Inspeccionar aldeas y reinos' },
  { id: 'land', label: 'Terreno', icon: 'mountain', color: '#9aa0ab', tip: 'Moldear el mundo: agua, tierra, bosques y montañas' },
  { id: 'life', label: 'Vida', icon: 'users', color: '#f6ead0', tip: 'Crear gente: aldeas y reinos nuevos' },
  { id: 'power', label: 'Poderes', icon: 'star', color: '#ffd166', tip: 'Poderes divinos: cuestan fe' },
];

export const TOOLS: Tool[] = [
  { id: 'inspect', group: 'look', label: 'Mirar', kind: 'inspect', icon: 'eye', color: '#cbd5e1', tip: 'Inspeccionar aldeas y reinos' },
  { id: 'water', group: 'land', label: 'Agua', kind: 'paint', tile: Tile.Water, icon: 'water', color: '#4c9be8', tip: 'Inundar: ahoga a quien esté encima' },
  { id: 'sand', group: 'land', label: 'Arena', kind: 'paint', tile: Tile.Sand, icon: 'sand', color: '#e3cf98', tip: 'Pintar arena' },
  { id: 'grass', group: 'land', label: 'Hierba', kind: 'paint', tile: Tile.Grass, icon: 'grass', color: '#7cc65a', tip: 'Pintar hierba: tierra fértil' },
  { id: 'forest', group: 'land', label: 'Bosque', kind: 'paint', tile: Tile.Forest, icon: 'forest', color: '#3f9a55', tip: 'Plantar bosque' },
  { id: 'mountain', group: 'land', label: 'Montaña', kind: 'paint', tile: Tile.Mountain, icon: 'mountain', color: '#9aa0ab', tip: 'Alzar montaña: aplasta a quien esté encima' },
  { id: 'human', group: 'life', label: 'Humano', kind: 'spawn', count: 1, icon: 'human', color: '#f6ead0', tip: 'Crear un humano: se une a una aldea o funda una' },
  { id: 'family', group: 'life', label: 'Familia', kind: 'spawn', count: 6, icon: 'users', color: '#f6d9a8', tip: 'Crear 6 humanos de golpe' },
  { id: 'tribe', group: 'life', label: 'Tribu', kind: 'spawn', count: 25, icon: 'home', color: '#f0c27a', tip: 'Crear 25 humanos: fundan un asentamiento con fuerza' },
  { id: 'smite', group: 'power', label: 'Rayo', kind: 'smite', icon: 'bolt', color: '#fbbf24', tip: 'Fulminar todo lo que haya en el radio · 6 de fe por uso', cost: 6 },
  { id: 'rain', group: 'power', label: 'Lluvia', kind: 'miracle', icon: 'cloud', color: '#8ec5ff', tip: 'Milagro: acaba con la sequía y trae lluvia · 60 de fe', cost: 60 },
  { id: 'drought', group: 'power', label: 'Sequía', kind: 'divine', power: 7, icon: 'sun', color: '#ffb347', tip: 'Castigo: un año sin lluvia y malas cosechas · 55 de fe', cost: 55 },
  { id: 'airstrike', group: 'power', label: 'Bombardeo', kind: 'divine', power: 11, icon: 'bolt', color: '#ff9d6b', tip: 'Bombardeo convencional: arrasa un área pequeña · 60 de fe', cost: 60 },
  { id: 'nuke', group: 'power', label: 'Nuclear', kind: 'divine', power: 10, icon: 'skull', color: '#b6f26b', tip: 'Bomba nuclear: arrasa un área enorme y la deja inhabitable durante siglos · 250 de fe', cost: 250 },
  { id: 'bless', group: 'power', label: 'Bendecir', kind: 'miracle', icon: 'star', color: '#ffe08a', tip: 'Bendecir la aldea más cercana: comida y contento · 40 de fe', cost: 40 },
  { id: 'harvest', group: 'power', label: 'Cosecha', kind: 'divine', power: 8, icon: 'sprout', color: '#8ee08a', tip: 'Cosecha excelente en la aldea cercana · 45 de fe', cost: 45 },
  { id: 'heal', group: 'power', label: 'Curar', kind: 'divine', power: 6, icon: 'leaf', color: '#7fe3d4', tip: 'Cura la epidemia de la zona y da inmunidad · 35 de fe', cost: 35 },
  { id: 'plague', group: 'power', label: 'Plaga', kind: 'divine', power: 2, icon: 'skull', color: '#9fd36b', tip: 'Desatar una epidemia en la aldea más cercana · 50 de fe', cost: 50 },
  { id: 'quake', group: 'power', label: 'Temblor', kind: 'divine', power: 4, icon: 'target', color: '#d9a066', tip: 'Terremoto sobre la aldea más cercana · 45 de fe', cost: 45 },
  { id: 'volcano', group: 'power', label: 'Volcán', kind: 'divine', power: 3, icon: 'mountain', color: '#ff7043', tip: 'Hacer estallar un volcán: lava, ceniza y un invierno largo · 120 de fe', cost: 120 },
  { id: 'prophet', group: 'power', label: 'Profeta', kind: 'divine', power: 1, icon: 'book', color: '#d6b3ff', tip: 'Un profeta convierte a las aldeas de alrededor y su reino adopta la nueva fe · 90 de fe', cost: 90 },
  { id: 'inspire', group: 'power', label: 'Inspirar', kind: 'divine', power: 5, icon: 'gem', color: '#7fe3d4', tip: 'Los sabios del reino de la aldea cercana descubren una técnica · 70 de fe', cost: 70 },
  { id: 'flood', group: 'power', label: 'Diluvio', kind: 'divine', power: 12, icon: 'cloud', color: '#6aa8ff', tip: 'Diluvio: los ríos se desbordan en todo el mundo y anegan campos y aldeas · 70 de fe', cost: 70 },
  { id: 'firerain', group: 'power', label: 'Fuego', kind: 'divine', power: 13, icon: 'skull', color: '#ff7a45', tip: 'Lluvia de fuego: bolas de fuego caen sobre la zona, prenden los edificios y matan gente · 80 de fe', cost: 80 },
  { id: 'shield', group: 'power', label: 'Escudo', kind: 'divine', power: 14, icon: 'gem', color: '#9ad7ff', tip: 'Escudo divino: la aldea cercana se rodea de murallas y recupera el ánimo · 55 de fe', cost: 55 },
  { id: 'manna', group: 'power', label: 'Maná', kind: 'divine', power: 15, icon: 'sprout', color: '#ffe9a0', tip: 'Maná: todas las aldeas del reino más cercano se llenan de comida · 75 de fe', cost: 75 },
  { id: 'peace', group: 'power', label: 'Paz', kind: 'divine', power: 9, icon: 'sword', color: '#7edc6c', tip: 'Paz divina: acaban todas las guerras del reino de la aldea cercana · 100 de fe', cost: 100 },
];

export interface Selection {
  kind: 'village' | 'kingdom';
  id: number;
}

export const state = {
  /** Modo de puntería: el jugador ordena un misil nuclear y debe elegir el objetivo con un clic. */
  targeting: null as { launcher: number; mode: 'nuke' | 'war' | 'peace' } | null,
  wasm: null as unknown as InitOutput,
  world: null as unknown as World,
  cam: { x: MAP / 2, y: MAP / 2, zoom: 2 },
  tool: TOOLS.find((t) => t.id === 'inspect')!,
  brush: 4,
  speed: 1,
  paused: false,
  selection: null as Selection | null,
  showTerritory: true,
  /** Flechas de campaña militar y estrategias sobre el mapa. */
  showWar: true,
  /** Niebla de guerra: reino con cuyos ojos se mira (null = se ve todo). */
  fogAs: null as number | null,
  /** Modo espectador: la cámara sigue sola los grandes sucesos. */
  spectator: false,
  showNames: true,
  showResources: true,
  /** Notificaciones emergentes de todo tipo; apagado: solo los sucesos importantes (el resto va al historial). */
  allNotices: (() => {
    try {
      return localStorage.getItem('numen.allNotices') === '1';
    } catch {
      return false;
    }
  })(),
  /** Avisos a pantalla completa (cintas) además de las notificaciones: apagados por defecto. */
  bigAlerts: (() => {
    try {
      return localStorage.getItem('numen.bigAlerts') === '1';
    } catch {
      return false;
    }
  })(),
};

const mem = () => state.wasm.memory.buffer;

/** Vistas sobre la memoria de WASM. Se recrean cada vez: crecer la memoria invalida las anteriores. */
export const views = {
  tiles: () => new Uint8Array(mem(), state.world.tiles_ptr(), state.world.tiles_len()),
  biome: () => new Uint8Array(mem(), state.world.biome_ptr(), state.world.tiles_len()),
  river: () => new Uint8Array(mem(), state.world.river_ptr(), state.world.tiles_len()),
  pos: () => new Float32Array(mem(), state.world.pos_ptr(), state.world.count() * 2),
  houses: () => new Uint16Array(mem(), state.world.houses_ptr(), state.world.house_count() * 4),
  road: () => new Uint8Array(mem(), state.world.road_ptr(), MAP * MAP),
  field: () => new Uint8Array(mem(), state.world.field_ptr(), MAP * MAP),
  villages: () => new Float32Array(mem(), state.world.villages_ptr(), state.world.village_count() * VS),
  kingdoms: () => new Float32Array(mem(), state.world.kingdoms_ptr(), state.world.kingdom_count() * KS),
  territory: () => new Uint16Array(mem(), state.world.territory_ptr(), MAP * MAP),
  home: () => new Uint16Array(mem(), state.world.home_ptr(), state.world.count()),
  job: () => new Uint8Array(mem(), state.world.job_ptr(), state.world.count()),
  flags: () => new Uint8Array(mem(), state.world.flags_ptr(), state.world.count()),
  resKind: () => new Uint8Array(mem(), state.world.res_kind_ptr(), MAP * MAP),
  resAmt: () => new Uint8Array(mem(), state.world.res_amt_ptr(), MAP * MAP),
  fallout: () => new Uint8Array(mem(), state.world.fallout_ptr(), state.world.fallout_len()),
  events: () => new Uint32Array(mem(), state.world.events_ptr(), state.world.event_count() * 4),
};

// Los nombres no cambian nunca: se piden a Rust una sola vez.
const villageNames = new Map<number, string>();
const kingdomNames = new Map<number, string>();

export function villageName(id: number): string {
  let n = villageNames.get(id);
  if (n === undefined) {
    n = state.world.village_name(id);
    villageNames.set(id, n);
  }
  return n;
}

export function kingdomName(id: number): string {
  let n = kingdomNames.get(id);
  if (n === undefined) {
    n = state.world.kingdom_name(id);
    kingdomNames.set(id, n);
  }
  return n;
}

export function renameVillage(id: number, name: string) {
  state.world.rename_village(id, name);
  villageNames.delete(id);
}

export function renameKingdom(id: number, name: string) {
  state.world.rename_kingdom(id, name);
  kingdomNames.delete(id);
}

export function clearNameCaches() {
  villageNames.clear();
  kingdomNames.clear();
}

export const year = () => Math.floor(state.world.tick_count() / 800) + 1;

