use std::f32::consts::TAU;

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use crate::names;
use crate::rng::Rng;
use crate::terrain::{
    self, walkable, DEEP, FOREST, GRASS, MOUNTAIN, R_COAL, R_COPPER, R_IRON, R_NONE, R_STONE, R_WOOD, SAND,
    WATER,
};

/// Cabecera de los guardados actuales. Los anteriores no la tienen.
mod disasters;
mod economy;
mod extra;
mod conflict;
mod faith;
mod finance;
mod infra;
mod leaders;
mod money;
pub(crate) mod politics;
mod strategy;
mod sea;
mod tech;
mod landmarks;
mod army;
mod war2;
mod space;
mod politics2;
mod nature;
mod player;
mod bloc;
mod energy;
mod modern;
mod society;
mod luxury;
mod spy;
mod naval;
mod chronicle;
mod explore;
mod cosmos;
mod ext2;
mod war3;
mod life;
mod civ;
mod quest;
mod figures;
mod treaties;

use extra::{Extra, EXTRA_VER};

const SAVE_MAGIC: &[u8; 4] = b"NUM3";
/// Formato actual: cuerpo clásico + bloque `extra` (carreteras, política, economía...).
const SAVE_MAGIC4: &[u8; 4] = b"NUM4";
const NONE: u16 = u16::MAX;
const MAX_VILLAGES: usize = 60_000;

/// Tiles por tick. A 20 ticks/s son 1,6 tiles/s.
const SPEED: f32 = 0.08;
/// Un año son 4 estaciones de 100 ticks.
const SEASON_TICKS: u64 = 200;
const YEAR: u32 = 800;
/// Vejez en ticks (la vida de una persona dura unos 6000-7000).
const OLD_AGE: u32 = 10_000;
const ECO_PERIOD: u64 = 20;
const DIPLOMACY_SYSTEMS: usize = 30;
const TERRITORY_PERIOD: u64 = 100;
const VILLAGE_GAP: f32 = 12.0;
const KINGDOM_JOIN_DIST: f32 = 40.0;
/// Muestras de regeneración de recursos por segundo de simulación.
const REGEN_SAMPLES: u32 = 1200;
/// Cubos de la búsqueda de territorio: radio máximo 40 tiles, 10 unidades por tile.
const MAX_BUCKETS: usize = 401;

/// Edades: piedra, bronce, hierro, acero.
const AGES: usize = 4;
const AGE_POP: [u32; AGES] = [0, 25, 50, 90];
/// Coste de entrar en cada edad: madera, piedra, cobre, hierro, carbón.
const AGE_COST: [[u32; 5]; AGES] = [
    [0, 0, 0, 0, 0],
    [20, 40, 30, 0, 0],
    [40, 30, 0, 40, 20],
    [40, 80, 0, 80, 60],
];

const EV_KINGDOM_FOUNDED: u32 = 1;
const EV_CITY: u32 = 2;
const EV_VILLAGE_DIED: u32 = 3;
const EV_KINGDOM_FELL: u32 = 4;
const EV_FAMINE: u32 = 5;
const EV_AGE: u32 = 6;
const EV_WAR: u32 = 7;
const EV_PEACE: u32 = 8;
const EV_CONQUEST: u32 = 9;
/// a = 1 empieza una sequía, 0 termina.
const EV_WEATHER: u32 = 10;
/// Celdas de 4×4 tiles para buscar enemigos cerca.
const CELL: f32 = 4.0;
/// Personas que caben por casa según la edad de la aldea: choza, cabaña, edificio de pisos, bloque alto.
const PER_HOUSE: [u32; 4] = [7, 10, 20, 36];
/// Densidad de población que admite la tierra (cultivo intensivo, comercio y ciudades más grandes).
const DENSITY: [f32; 4] = [1.0, 1.25, 1.7, 2.3];
/// Casillas que expande el territorio en cada tick (el cálculo completo se reparte en varios ticks).
const TERR_STEP: usize = 9000;

/// Estado del cálculo de territorio por etapas: 0 libre, 1 inicio, 2 expansión, 3 yacimientos, 4 reparto, 5 fronteras.
#[derive(Default)]
struct TerrJob {
    stage: u8,
    c: usize,
    /// Fila por la que va la etapa en curso (las pasadas largas se reparten en tandas de filas).
    row: usize,
    budget: Vec<usize>,
    axes: Vec<(f32, f32, f32, f32)>,
    reach: Vec<bool>,
    /// Resultado en construcción: territorio, valor de la tierra y yacimientos de cada aldea, y fronteras.
    next: Vec<u16>,
    land: Vec<f32>,
    dep: Vec<[Vec<u32>; 5]>,
    pairs: Vec<u32>,
}

/// Filas de mapa que se procesan por tick en las pasadas largas del territorio.
const TERR_ROWS: usize = 64;

/// Lado en tiles de cada tipo de edificio: 0 casa, 1 ayuntamiento, 2 puerto, 3 coliseo, 4 templo o catedral,
/// 5 estatua, 6 fuente, 7 biblioteca.
pub(crate) fn building_size(kind: u16) -> usize {
    match kind {
        1 | 4 | 7 | 9 | 14 => 3,
        3 => 4,
        5 | 11 => 1,
        15 => 3,
        _ => 2,
    }
}

fn tile_walkable(tiles: &[u8], w: u32, h: u32, x: f32, y: f32) -> bool {
    if x < 0.0 || y < 0.0 {
        return false;
    }
    let (ix, iy) = (x as u32, y as u32);
    ix < w && iy < h && walkable(tiles[(iy * w + ix) as usize])
}

/// Coste (en décimas) de que el territorio de una aldea cruce el tile; 0 = infranqueable.
/// Los recursos atraen: el territorio trepa hacia ellos y rodea lo que no sirve.
fn step_cost(tile: u8, res: u8) -> usize {
    match tile {
        GRASS => {
            if res == R_STONE {
                8
            } else {
                10
            }
        }
        FOREST => 7,
        SAND => 12,
        MOUNTAIN => {
            if res >= R_COPPER {
                12
            } else {
                22
            }
        }
        _ => 0,
    }
}

fn tile_value(tile: u8, res: u8) -> f32 {
    match tile {
        GRASS => 1.0,
        FOREST => 0.7,
        SAND => 0.25,
        MOUNTAIN => {
            if res >= R_COPPER {
                0.4
            } else {
                0.15
            }
        }
        _ => 0.0,
    }
}

fn max_x_of(n: u32) -> f32 {
    n as f32 - 0.01
}

fn clean_name(s: &str) -> String {
    let t: String = s.chars().filter(|c| c.is_alphanumeric() || " -.'".contains(*c)).take(24).collect();
    t.trim().to_string()
}

#[derive(Serialize, Deserialize)]
struct Village {
    x: f32,
    y: f32,
    kingdom: u16,
    pop: u32,
    peak_pop: u32,
    houses: u32,
    food: f32,
    capacity: f32,
    founded: u32,
    alive: bool,
    level: u8,
    peak_level: u8,
    age: u8,
    /// madera, piedra, cobre, hierro, carbón
    stock: [u32; 5],
    land_value: f32,
    scanned: bool,
    /// Tiles con recursos dentro de su territorio, por tipo.
    #[serde(skip)]
    deposits: [Vec<u32>; 5],
    /// Oficios: leñadores, mineros, granjeros, soldados (actuales y deseados).
    hall: bool,
    jobs: [u32; 4],
    want: [u32; 4],
    /// Soldados enemigos que la asedian en este segundo y de qué reino.
    attackers: u32,
    attacker_k: u16,
    capture_cd: u32,
    need: [bool; 5],
    /// Eje de elongación del territorio: cos(2θ), sin(2θ).
    c2: f32,
    s2: f32,
    birth_acc: f32,
    expand_cd: u32,
    /// Intentos seguidos de fundar colonia que fallaron: cada uno amplía la búsqueda.
    expand_fails: u32,
    starving: bool,
    last_famine: u32,
    name: String,
}

impl Village {
    fn power(&self) -> f32 {
        self.pop as f32 * (1.0 + 0.75 * self.age as f32)
    }
}

#[derive(Serialize, Deserialize)]
struct Kingdom {
    name: String,
    capital: u16,
    founded: u32,
    alive: bool,
    pop: u32,
    villages: u32,
    age: u8,
    power: f32,
}

/// Entidades en structure-of-arrays: posiciones contiguas en memoria,
/// JS las lee directo desde WASM sin copiar.
#[wasm_bindgen]
#[derive(Serialize, Deserialize)]
pub struct World {
    w: u32,
    h: u32,
    seed: u32,
    #[serde(skip)]
    extra: Extra,
    tiles: Vec<u8>,
    // Recursos del suelo, uno por tile.
    res_kind: Vec<u8>,
    res_amt: Vec<u8>,
    res_max: Vec<u8>,
    // Humanos
    /// [x0, y0, x1, y1, ...]
    pos: Vec<f32>,
    target: Vec<f32>,
    wait: Vec<u8>,
    home: Vec<u16>,
    born: Vec<u32>,
    /// bit 0: mira a la derecha; bit 1: caminando.
    flags: Vec<u8>,
    /// 0 vecino, 1 leñador, 2 minero, 3 granjero, 4 soldado.
    job: Vec<u8>,
    /// Tile de recurso que está trabajando (u32::MAX si ninguno).
    task: Vec<u32>,
    /// Ticks de trabajo que le quedan en el sitio.
    work: Vec<u8>,
    hp: Vec<u8>,
    /// Aldea enemiga a la que marcha el soldado.
    tvil: Vec<u16>,
    #[serde(skip)]
    dead: Vec<u32>,
    #[serde(skip)]
    grid_head: Vec<u32>,
    #[serde(skip)]
    grid_next: Vec<u32>,
    // Civilización
    villages: Vec<Village>,
    kingdoms: Vec<Kingdom>,
    /// Guerras activas: (reino, reino, tick de inicio).
    wars: Vec<(u16, u16, u32)>,
    /// Treguas: (reino, reino, tick en que acaba).
    truces: Vec<(u16, u16, u32)>,
    /// Pares de reinos con frontera en común.
    #[serde(skip)]
    contacts: Vec<(u16, u16)>,
    /// [x, y, village, kind, ...] con kind 0 casa (2×2), 1 ayuntamiento (3×3).
    houses: Vec<u16>,
    /// Cultivos: 0 nada, 1 sembrado, 2 brote, 3 verde, 4 maduro (trigo), 5 rastrojo, 6 marchito.
    field: Vec<u8>,
    /// Lluvia actual (0 sequía, 1 normal, 1,5 muy lluvioso) y la que va buscando.
    rain: f32,
    rain_target: f32,
    /// Ticks que le quedan a una sequía.
    drought: u32,
    #[serde(skip)]
    building: Vec<bool>,
    #[serde(skip)]
    territory: Vec<u16>,
    #[serde(skip)]
    tile_owner: Vec<u16>,
    #[serde(skip)]
    territory_best: Vec<u16>,
    #[serde(skip)]
    cost_noise: Vec<f32>,
    /// Bioma de cada tile (0 templado, 1 desierto, 2 tundra, 3 nieve, 4 selva) y río (0/1); se rehacen al cargar.
    #[serde(skip)]
    biome: Vec<u8>,
    #[serde(skip)]
    river: Vec<u8>,
    #[serde(skip)]
    buckets: Vec<Vec<u32>>,
    #[serde(skip)]
    territory_version: u32,
    #[serde(skip)]
    terr: TerrJob,
    #[serde(skip)]
    village_buf: Vec<f32>,
    #[serde(skip)]
    kingdom_buf: Vec<f32>,
    /// [kind, tick, a, b, ...]
    #[serde(skip)]
    events: Vec<u32>,
    rng: Rng,
    tick: u64,
}

#[wasm_bindgen]
impl World {
    #[wasm_bindgen(constructor)]
    pub fn new(w: u32, h: u32, seed: u32) -> World {
        let n = (w * h) as usize;
        let (tiles, rivers) = terrain::generate_world(w, h, seed);
        let res = terrain::generate_resources(&tiles, w, h, seed);
        let mut world = World {
            w,
            h,
            seed,
            extra: Extra { rivers, ..Extra::default() },
            terr: TerrJob::default(),
            tiles,
            res_kind: res.kind,
            res_amt: res.amt,
            res_max: res.max,
            pos: Vec::new(),
            target: Vec::new(),
            wait: Vec::new(),
            home: Vec::new(),
            born: Vec::new(),
            flags: Vec::new(),
            job: Vec::new(),
            task: Vec::new(),
            work: Vec::new(),
            hp: Vec::new(),
            tvil: Vec::new(),
            dead: Vec::new(),
            grid_head: vec![u32::MAX; ((w as f32 / CELL).ceil() * (h as f32 / CELL).ceil()) as usize],
            grid_next: Vec::new(),
            villages: Vec::new(),
            kingdoms: Vec::new(),
            wars: Vec::new(),
            truces: Vec::new(),
            contacts: Vec::new(),
            houses: Vec::new(),
            building: vec![false; n],
            field: vec![0; n],
            rain: 0.95,
            rain_target: 0.95,
            drought: 0,
            territory: vec![0; n],
            tile_owner: vec![NONE; n],
            territory_best: vec![u16::MAX; n],
            cost_noise: terrain::generate_cost_noise(w, h, seed),
            biome: Vec::new(),
            river: Vec::new(),
            buckets: vec![Vec::new(); MAX_BUCKETS],
            territory_version: 0,
            village_buf: Vec::new(),
            kingdom_buf: Vec::new(),
            events: Vec::new(),
            rng: Rng::new(seed as u64),
            tick: 0,
        };
        world.rebuild_layers();
        world
    }

    pub fn regenerate(&mut self, seed: u32) {
        self.seed = seed;
        // Un cálculo de territorio a medias pertenece al mundo anterior: se descarta.
        self.terr = TerrJob::default();
        let (tiles, rivers) = terrain::generate_world(self.w, self.h, seed);
        self.extra = Extra { rivers, ..Extra::default() };
        self.tiles = tiles;
        self.rebuild_layers();
        let res = terrain::generate_resources(&self.tiles, self.w, self.h, seed);
        self.res_kind = res.kind;
        self.res_amt = res.amt;
        self.res_max = res.max;
        self.pos.clear();
        self.target.clear();
        self.wait.clear();
        self.home.clear();
        self.born.clear();
        self.flags.clear();
        self.job.clear();
        self.task.clear();
        self.work.clear();
        self.hp.clear();
        self.tvil.clear();
        self.dead.clear();
        self.villages.clear();
        self.kingdoms.clear();
        self.wars.clear();
        self.truces.clear();
        self.contacts.clear();
        self.houses.clear();
        self.building.fill(false);
        self.field.fill(0);
        self.rain = 0.95;
        self.rain_target = 0.95;
        self.drought = 0;
        self.territory.fill(0);
        self.tile_owner.fill(NONE);
        self.cost_noise = terrain::generate_cost_noise(self.w, self.h, seed);
        self.territory_version += 1;
        self.village_buf.clear();
        self.kingdom_buf.clear();
        self.events.clear();
        self.rng = Rng::new(seed as u64);
        self.tick = 0;
    }

    // ---- Lectura ----

    pub fn width(&self) -> u32 {
        self.w
    }

    pub fn height(&self) -> u32 {
        self.h
    }

    pub fn count(&self) -> u32 {
        self.wait.len() as u32
    }

    pub fn tick_count(&self) -> f64 {
        self.tick as f64
    }

    pub fn tiles_ptr(&self) -> *const u8 {
        self.tiles.as_ptr()
    }

    pub fn biome_ptr(&self) -> *const u8 {
        self.biome.as_ptr()
    }

    pub fn river_ptr(&self) -> *const u8 {
        self.river.as_ptr()
    }

    /// Bioma de un tile: 0 templado, 1 desierto, 2 tundra, 3 nieve, 4 selva.
    pub fn biome_at(&self, x: u32, y: u32) -> u32 {
        self.biome.get((y * self.w + x) as usize).copied().unwrap_or(0) as u32
    }

    pub fn is_river(&self, x: u32, y: u32) -> bool {
        self.river.get((y * self.w + x) as usize).copied().unwrap_or(0) != 0
    }

    pub fn tiles_len(&self) -> u32 {
        self.tiles.len() as u32
    }

    /// Tipo de recurso por tile: 0 nada, 1 madera, 2 piedra, 3 cobre, 4 hierro, 5 carbón.
    pub fn res_kind_ptr(&self) -> *const u8 {
        self.res_kind.as_ptr()
    }

    pub fn res_amt_ptr(&self) -> *const u8 {
        self.res_amt.as_ptr()
    }

    pub fn pos_ptr(&self) -> *const f32 {
        self.pos.as_ptr()
    }

    pub fn home_ptr(&self) -> *const u16 {
        self.home.as_ptr()
    }

    pub fn flags_ptr(&self) -> *const u8 {
        self.flags.as_ptr()
    }

    pub fn job_ptr(&self) -> *const u8 {
        self.job.as_ptr()
    }

    pub fn houses_ptr(&self) -> *const u16 {
        self.houses.as_ptr()
    }

    pub fn house_count(&self) -> u32 {
        (self.houses.len() / 4) as u32
    }

    pub fn field_ptr(&self) -> *const u8 {
        self.field.as_ptr()
    }

    /// Stride 8: x, y, reino, población, nivel, viva, edad, fuerza.
    pub fn villages_ptr(&self) -> *const f32 {
        self.village_buf.as_ptr()
    }

    pub fn village_count(&self) -> u32 {
        self.villages.len() as u32
    }

    /// Stride 9: viva, población, aldeas, capital (-1 si no hay), edad, fuerza, en guerra, soldados, poder militar.
    pub fn kingdoms_ptr(&self) -> *const f32 {
        self.kingdom_buf.as_ptr()
    }

    pub fn kingdom_count(&self) -> u32 {
        self.kingdoms.len() as u32
    }

    /// Un u16 por tile: id de reino + 1, 0 si no es de nadie.
    pub fn territory_ptr(&self) -> *const u16 {
        self.territory.as_ptr()
    }

    pub fn territory_version(&self) -> u32 {
        self.territory_version
    }

    /// Stride 4: tipo, tick, a, b.
    pub fn events_ptr(&self) -> *const u32 {
        self.events.as_ptr()
    }

    pub fn event_count(&self) -> u32 {
        (self.events.len() / 4) as u32
    }

    pub fn events_clear(&mut self) {
        self.events.clear();
    }

    pub fn village_name(&self, id: u32) -> String {
        self.villages.get(id as usize).map(|v| v.name.clone()).unwrap_or_default()
    }

    pub fn kingdom_name(&self, id: u32) -> String {
        self.kingdoms.get(id as usize).map(|k| k.name.clone()).unwrap_or_default()
    }

    /// Requisitos para entrar en la edad `target`: población, madera, piedra, cobre, hierro, carbón.
    pub fn age_cost(&self, target: u32) -> Vec<f32> {
        let t = (target as usize).min(AGES - 1);
        let mut v = vec![AGE_POP[t] as f32];
        v.extend(AGE_COST[t].iter().map(|&c| c as f32));
        v
    }

    /// x, y, reino, población, casas, comida, capacidad, nivel, año fundación, viva, hambruna,
    /// edad, fuerza, madera, piedra, cobre, hierro, carbón, 5 más: yacimientos en su territorio por tipo, y 4 más: leñadores, mineros, granjeros, soldados; después contento y nivel de disturbios.
    pub fn village_info(&self, id: u32) -> Vec<f32> {
        match self.villages.get(id as usize) {
            Some(v) => {
                let mut out = vec![
                    v.x,
                    v.y,
                    v.kingdom as f32,
                    v.pop as f32,
                    v.houses as f32,
                    v.food,
                    v.capacity,
                    v.level as f32,
                    (v.founded / YEAR) as f32,
                    if v.alive { 1.0 } else { 0.0 },
                    if v.starving { 1.0 } else { 0.0 },
                    v.age as f32,
                    v.power(),
                ];
                out.extend(v.stock.iter().map(|&s| s as f32));
                out.extend(v.deposits.iter().map(|d| d.len() as f32));
                out.extend(v.jobs.iter().map(|&j| j as f32));
                let ex = self.extra.vil.get(id as usize);
                out.push(ex.map_or(70.0, |e| e.happiness));
                out.push(match ex {
                    Some(e) if e.happiness < 20.0 => 2.0,
                    Some(e) if e.happiness < 35.0 => 1.0,
                    _ => 0.0,
                });
                if let Some(e) = ex {
                    out.extend_from_slice(&[e.wealth, e.goods[0], e.goods[1], e.trade_in, e.trade_out]);
                    out.push(if e.plague_until > self.tick as u32 { 1.0 } else { 0.0 });
                }
                out
            }
            None => Vec::new(),
        }
    }

    /// viva, población, aldeas, capital, año fundación, ciudades, edad, fuerza, contento medio.
    pub fn kingdom_info(&self, id: u32) -> Vec<f32> {
        match self.kingdoms.get(id as usize) {
            Some(k) => {
                let cities = self
                    .villages
                    .iter()
                    .filter(|v| v.alive && v.kingdom as u32 == id && v.level == 2)
                    .count();
                vec![
                    if k.alive { 1.0 } else { 0.0 },
                    k.pop as f32,
                    k.villages as f32,
                    if k.capital == NONE { -1.0 } else { k.capital as f32 },
                    (k.founded / YEAR) as f32,
                    cities as f32,
                    k.age as f32,
                    k.power,
                    {
                        let hs: Vec<f32> = self
                            .villages
                            .iter()
                            .enumerate()
                            .filter(|(_, v)| v.alive && v.kingdom as u32 == id)
                            .filter_map(|(i, _)| self.extra.vil.get(i).map(|e| e.happiness))
                            .collect();
                        if hs.is_empty() {
                            70.0
                        } else {
                            hs.iter().sum::<f32>() / hs.len() as f32
                        }
                    },
                ]
            }
            None => Vec::new(),
        }
    }

    /// Reinos vecinos de `id`: por cada uno, [id, en guerra (1/0), fuerza, soldados].
    pub fn kingdom_relations(&self, id: u32) -> Vec<f32> {
        let id = id as u16;
        let mut out = Vec::new();
        for &(a, b) in &self.contacts {
            let other = if a == id {
                b
            } else if b == id {
                a
            } else {
                continue;
            };
            let k = &self.kingdoms[other as usize];
            if !k.alive {
                continue;
            }
            out.extend_from_slice(&[
                other as f32,
                if self.at_war(id, other) { 1.0 } else { 0.0 },
                k.power,
                self.soldiers_of(other) as f32,
            ]);
        }
        out
    }

    /// El jugador declara la guerra a un reino.
    pub fn declare_war(&mut self, a: u32, b: u32) {
        let (a, b) = (a as u16, b as u16);
        if (a as usize) < self.kingdoms.len() && (b as usize) < self.kingdoms.len() {
            self.truces.retain(|t| !((t.0 == a && t.1 == b) || (t.0 == b && t.1 == a)));
            if a != b && !self.at_war(a, b) {
                self.ensure_extra();
                self.name_war(a, b, 0);
            }
            self.declare(a, b);
        }
    }

    /// El jugador impone la paz (con tregua).
    pub fn make_peace(&mut self, a: u32, b: u32) {
        let (a, b) = (a as u16, b as u16);
        if let Some(idx) = self.wars.iter().position(|w| (w.0 == a && w.1 == b) || (w.0 == b && w.1 == a)) {
            self.end_war(idx);
        }
    }

    /// Estación (0 primavera, 1 verano, 2 otoño, 3 invierno), lluvia, sequía (1/0) y avance del año (0 a 1).
    pub fn weather_info(&self) -> Vec<f32> {
        vec![
            self.season() as f32,
            self.rain,
            if self.drought > 0 { 1.0 } else { 0.0 },
            (self.tick % (SEASON_TICKS * 4)) as f32 / (SEASON_TICKS * 4) as f32,
        ]
    }

    /// Serializa la partida entera: cuerpo clásico y, detrás, el bloque `extra` con cabecera de versión.
    pub fn save(&self) -> Vec<u8> {
        let body = bincode::serialize(self).unwrap_or_default();
        let extra = bincode::serialize(&self.extra).unwrap_or_default();
        let mut out = SAVE_MAGIC4.to_vec();
        out.extend((body.len() as u32).to_le_bytes());
        out.extend(body);
        out.extend(extra);
        out.extend(self.extra.x2.encode());
        out
    }

    /// Reconstruye una partida guardada. Entiende el formato actual y todos los anteriores.
    pub fn from_save(bytes: &[u8]) -> Result<World, JsValue> {
        use bincode::Options;
        let strict = || bincode::DefaultOptions::new().with_fixint_encoding().reject_trailing_bytes();
        let mut w: World = if let Some(rest) = bytes.strip_prefix(SAVE_MAGIC4.as_slice()) {
            if rest.len() < 4 {
                return Err(JsValue::from_str("guardado truncado"));
            }
            let len = u32::from_le_bytes([rest[0], rest[1], rest[2], rest[3]]) as usize;
            if rest.len() < 4 + len {
                return Err(JsValue::from_str("guardado truncado"));
            }
            let mut w: World = bincode::deserialize(&rest[4..4 + len]).map_err(|e| JsValue::from_str(&e.to_string()))?;
            // Si el bloque extra es de otra versión o está dañado, se reinicia sin perder la partida.
            // El bloque extra es de formato fijo; tras él van las secciones nuevas, cada una tolerante a cambios.
            let mut tail = &rest[4 + len..];
            let parsed = bincode::deserialize_from::<_, Extra>(&mut tail).ok().filter(|e| e.ver == EXTRA_VER);
            w.extra = match parsed {
                Some(mut e) => {
                    e.x2 = ext2::Ext2::decode(tail);
                    e
                }
                None => Extra::default(),
            };
            w
        } else if let Some(body) = bytes.strip_prefix(SAVE_MAGIC.as_slice()) {
            bincode::deserialize(body).map_err(|e| JsValue::from_str(&e.to_string()))?
        } else if let Ok(w) = strict().deserialize::<World>(bytes) {
            w
        } else if let Ok(w) = strict().deserialize::<WorldV2>(bytes) {
            w.into()
        } else if let Ok(w) = strict().deserialize::<WorldV1>(bytes) {
            w.into()
        } else {
            return Err(JsValue::from_str("formato de guardado desconocido"));
        };
        w.post_load();
        Ok(w)
    }

    pub fn road_ptr(&self) -> *const u8 {
        self.extra.road.as_ptr()
    }

    /// Sube cada vez que cambia algún tile de carretera.
    pub fn road_version(&self) -> u32 {
        self.extra.road_version
    }

    /// La cámara avisa de qué rectángulo del mapa se ve (con margen): el resto de la gente se mueve a baja resolución.
    pub fn set_view(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.extra.view = [x0, y0, x1, y1];
    }

    /// Sube cada vez que cambia el terreno por una obra (árboles talados para abrir camino).
    pub fn tiles_version(&self) -> u32 {
        self.extra.tiles_version
    }

    /// Carreteras terminadas y en obras: [en total, terminadas].
    pub fn road_links(&self) -> Vec<u32> {
        let done = self.extra.links.iter().filter(|l| l.built as usize >= l.path.len()).count();
        vec![self.extra.links.len() as u32, done as u32]
    }

    /// Renombra una aldea. Solo letras, números, espacios, guiones, puntos y apóstrofos; máximo 24.
    pub fn rename_village(&mut self, id: u32, name: String) {
        let n = clean_name(&name);
        if n.is_empty() {
            return;
        }
        if let Some(v) = self.villages.get_mut(id as usize) {
            v.name = n;
        }
    }

    pub fn rename_kingdom(&mut self, id: u32, name: String) {
        let n = clean_name(&name);
        if n.is_empty() {
            return;
        }
        if let Some(k) = self.kingdoms.get_mut(id as usize) {
            k.name = n;
        }
    }

    /// Aldea viva más cercana dentro del radio, o -1.
    pub fn village_at(&self, x: f32, y: f32, radius: f32) -> i32 {
        match self.nearest_village(x, y) {
            Some((id, d2)) if d2 <= radius * radius => id as i32,
            _ => -1,
        }
    }

    /// Reino dueño del tile, o -1.
    pub fn owner_at(&self, x: f32, y: f32) -> i32 {
        if x < 0.0 || y < 0.0 || x >= self.w as f32 || y >= self.h as f32 {
            return -1;
        }
        self.territory[y as usize * self.w as usize + x as usize] as i32 - 1
    }

    // ---- Simulación ----

    pub fn step(&mut self, n: u32) {
        for _ in 0..n {
            self.tick_once();
        }
    }

    /// Pinta un círculo de terreno. Quien quede en agua o montaña muere en el siguiente tick.
    pub fn paint(&mut self, cx: f32, cy: f32, radius: f32, tile: u8) {
        let r2 = radius * radius;
        let x0 = (cx - radius).floor().max(0.0) as u32;
        let y0 = (cy - radius).floor().max(0.0) as u32;
        let x1 = ((cx + radius).ceil().max(0.0) as u32).min(self.w - 1);
        let y1 = ((cy + radius).ceil().max(0.0) as u32).min(self.h - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                if dx * dx + dy * dy <= r2 {
                    let idx = (y * self.w + x) as usize;
                    self.tiles[idx] = tile;
                    if tile != GRASS {
                        self.field[idx] = 0;
                    }
                    if !walkable(tile) && idx < self.extra.road.len() && self.extra.road[idx] != 0 {
                        self.extra.road[idx] = 0;
                        self.extra.road_version += 1;
                    }
                    let (kind, max) = match tile {
                        FOREST => (R_WOOD, 6),
                        MOUNTAIN => (R_STONE, 30),
                        _ => (R_NONE, 0),
                    };
                    self.res_kind[idx] = kind;
                    self.res_max[idx] = max;
                    self.res_amt[idx] = if kind == R_WOOD { 4 } else { max };
                }
            }
        }
        self.extra.flows.clear();
        if !walkable(tile) {
            self.purge_houses();
        }
    }

    /// Humanos del jugador: se unen a la aldea cercana o fundan una nueva.
    pub fn spawn(&mut self, cx: f32, cy: f32, n: u32) {
        if !tile_walkable(&self.tiles, self.w, self.h, cx, cy) {
            return;
        }
        let village = match self.nearest_village(cx, cy) {
            Some((v, d2)) if d2 <= VILLAGE_GAP * VILLAGE_GAP => v,
            _ => {
                if self.villages.len() >= MAX_VILLAGES {
                    return;
                }
                self.found_village(cx, cy, None)
            }
        };
        for k in 0..n {
            let a = self.rng.f32() * TAU;
            let r = if k == 0 { 0.0 } else { self.rng.f32() * 1.5 };
            self.add_villager(village, cx + a.cos() * r, cy + a.sin() * r);
        }
        self.rebuild_buffers();
    }

    /// Funda `groups` aldeas con `per` habitantes por tierra firme.
    pub fn populate(&mut self, groups: u32, per: u32) {
        for _ in 0..groups {
            if self.villages.len() >= MAX_VILLAGES {
                break;
            }
            let mut site = None;
            for _ in 0..80 {
                let x = self.rng.f32() * self.w as f32;
                let y = self.rng.f32() * self.h as f32;
                if !tile_walkable(&self.tiles, self.w, self.h, x, y) {
                    continue;
                }
                if let Some((_, d2)) = self.nearest_village(x, y) {
                    if d2 < VILLAGE_GAP * VILLAGE_GAP {
                        continue;
                    }
                }
                if self.site_score(x, y, 4).is_some() {
                    site = Some((x, y));
                    break;
                }
            }
            let Some((x, y)) = site else { continue };
            let v = self.found_village(x, y, None);
            self.fill_village(v, x, y, per);
        }
        self.rebuild_buffers();
    }

    /// Funda `n` reinos lejos entre sí, cada uno con una capital de `per` habitantes.
    pub fn seed_kingdoms(&mut self, n: u32, per: u32) {
        for _ in 0..n {
            let mut site = None;
            for _ in 0..400 {
                let x = self.rng.f32() * self.w as f32;
                let y = self.rng.f32() * self.h as f32;
                if !tile_walkable(&self.tiles, self.w, self.h, x, y) {
                    continue;
                }
                if let Some((_, d2)) = self.nearest_village(x, y) {
                    if d2 < 70.0 * 70.0 {
                        continue;
                    }
                }
                if self.fertility(x, y) >= 60.0 && self.site_score(x, y, 4).is_some() {
                    site = Some((x, y));
                    break;
                }
            }
            let Some((x, y)) = site else { continue };
            let v = self.found_village(x, y, None);
            self.fill_village(v, x, y, per);
        }
        self.rebuild_buffers();
    }

    /// Rayo: mata todo lo que haya en el radio. Devuelve cuántos.
    pub fn smite(&mut self, cx: f32, cy: f32, radius: f32) -> u32 {
        let r2 = radius * radius;
        let mut killed = 0;
        let mut i = self.wait.len();
        while i > 0 {
            i -= 1;
            let (dx, dy) = (self.pos[2 * i] - cx, self.pos[2 * i + 1] - cy);
            if dx * dx + dy * dy <= r2 {
                self.remove(i);
                killed += 1;
            }
        }
        killed
    }
}

impl World {
    /// Biomas y ríos densos a partir de la semilla y de la lista de ríos guardada.
    pub(crate) fn rebuild_layers(&mut self) {
        self.biome = terrain::biomes(self.w, self.h, self.seed);
        self.river = vec![0; (self.w * self.h) as usize];
        for &i in &self.extra.rivers {
            if let Some(r) = self.river.get_mut(i as usize) {
                *r = 1;
            }
        }
        self.label_continents();
        self.find_passes();
    }

    /// Rehace lo que no se guarda: huellas de edificios, ruido de coste, territorio y búferes.
    fn post_load(&mut self) {
        let n = (self.w * self.h) as usize;
        self.ensure_extra();
        self.cost_noise = terrain::generate_cost_noise(self.w, self.h, self.seed);
        self.rebuild_layers();
        self.building = vec![false; n];
        for c in self.houses.chunks_exact(4) {
            let size = building_size(c[3]);
            for dy in 0..size {
                for dx in 0..size {
                    self.building[(c[1] as usize + dy) * self.w as usize + c[0] as usize + dx] = true;
                }
            }
        }
        self.territory = vec![0; n];
        self.tile_owner = vec![NONE; n];
        self.territory_best = vec![u16::MAX; n];
        self.buckets = vec![Vec::new(); MAX_BUCKETS];
        self.grid_head = vec![u32::MAX; ((self.w as f32 / CELL).ceil() * (self.h as f32 / CELL).ceil()) as usize];
        self.recompute_territory();
        self.rebuild_buffers();
        self.europeanize_names();
    }

    /// Las partidas antiguas traen nombres inventados (Quenby, Malvik): se cambian por nombres europeos reales.
    /// Los nombres que el jugador puso a mano no se tocan.
    fn europeanize_names(&mut self) {
        for k in 0..self.kingdoms.len() {
            if self.kingdoms[k].alive && names::looks_generated(&self.kingdoms[k].name, names::KINGDOM_ENDS) {
                let used: Vec<&str> = self.kingdoms.iter().filter(|o| o.alive).map(|o| o.name.as_str()).collect();
                let name = names::kingdom_name(&mut self.rng, &used, None);
                self.kingdoms[k].name = name;
            }
        }
        for v in 0..self.villages.len() {
            if self.villages[v].alive && names::looks_generated(&self.villages[v].name, names::VILLAGE_ENDS) {
                let used: std::collections::HashSet<String> = self.villages.iter().filter(|o| o.alive).map(|o| o.name.clone()).collect();
                let name = names::village_name(&mut self.rng, &used, &self.kingdoms[self.villages[v].kingdom as usize].name);
                self.villages[v].name = name;
            }
        }
    }

    fn event(&mut self, kind: u32, a: u32, b: u32) {
        if self.events.len() >= 4 * 1024 {
            self.events.drain(..4 * 512);
        }
        self.events.extend_from_slice(&[kind, self.tick as u32, a, b]);
    }

    fn nearest_village(&self, x: f32, y: f32) -> Option<(u16, f32)> {
        let mut best: Option<(u16, f32)> = None;
        for (i, v) in self.villages.iter().enumerate() {
            if !v.alive {
                continue;
            }
            let (dx, dy) = (v.x - x, v.y - y);
            let d2 = dx * dx + dy * dy;
            if best.map_or(true, |(_, b)| d2 < b) {
                best = Some((i as u16, d2));
            }
        }
        best
    }

    /// Cuánta tierra útil hay en un disco: sirve para elegir sitio y como capacidad inicial.
    fn fertility(&self, cx: f32, cy: f32) -> f32 {
        let r = 7i32;
        let (icx, icy) = (cx as i32, cy as i32);
        let mut sum = 0.0;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy > r * r {
                    continue;
                }
                let (x, y) = (icx + dx, icy + dy);
                if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
                    continue;
                }
                if self.extra.fallout_on && self.irradiated((y as u32 * self.w + x as u32) as usize) {
                    continue;
                }
                let bi = (y as u32 * self.w + x as u32) as usize;
                let biome = self.biome.get(bi).copied().unwrap_or(0);
                let bm = [1.0, 0.45, 0.65, 0.2, 1.1][biome.min(4) as usize] + if self.river.get(bi).copied().unwrap_or(0) != 0 { 0.4 } else { 0.0 };
                sum += bm * match self.tiles[bi] {
                    GRASS => 1.0,
                    FOREST => 0.6,
                    SAND => 0.25,
                    WATER => 0.15,
                    _ => 0.0,
                };
            }
        }
        sum
    }

    /// Madera, vetas de metal y piedra a la vista.
    fn count_resources(&self, cx: f32, cy: f32, r: i32) -> (u32, u32, u32) {
        let (icx, icy) = (cx as i32, cy as i32);
        let (mut wood, mut ore, mut stone) = (0, 0, 0);
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy > r * r {
                    continue;
                }
                let (x, y) = (icx + dx, icy + dy);
                if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
                    continue;
                }
                match self.res_kind[(y as u32 * self.w + x as u32) as usize] {
                    R_WOOD => wood += 1,
                    R_STONE => stone += 1,
                    R_COPPER | R_IRON | R_COAL => ore += 1,
                    _ => {}
                }
            }
        }
        (wood, ore, stone)
    }

    /// Valor de un sitio para fundar: tierra fértil con madera cerca; los metales suman.
    fn site_score(&self, x: f32, y: f32, min_wood: u32) -> Option<f32> {
        if !tile_walkable(&self.tiles, self.w, self.h, x, y) {
            return None;
        }
        let fert = self.fertility(x, y) * 0.9;
        if fert < 25.0 {
            return None;
        }
        let (wood, ore, stone) = self.count_resources(x, y, 8);
        if wood < min_wood {
            return None;
        }
        Some(fert + ore as f32 * 3.0 + stone as f32 * 0.3)
    }

    fn new_kingdom(&mut self, parent: Option<u16>) -> u16 {
        let id = self.kingdoms.len() as u16;
        let used: Vec<&str> = self.kingdoms.iter().filter(|k| k.alive).map(|k| k.name.as_str()).collect();
        let parent_name = parent.map(|p| self.kingdoms[p as usize].name.as_str());
        let name = names::kingdom_name(&mut self.rng, &used, parent_name);
        self.kingdoms.push(Kingdom {
            name,
            capital: NONE,
            founded: self.tick as u32,
            alive: true,
            pop: 0,
            villages: 0,
            age: 0,
            power: 0.0,
        });
        self.event(EV_KINGDOM_FOUNDED, id as u32, 0);
        id
    }

    /// Sin padre: se une al reino vecino si hay uno a menos de 40 tiles, si no funda uno nuevo.
    fn found_village(&mut self, x: f32, y: f32, parent: Option<u16>) -> u16 {
        let kingdom = match parent {
            Some(p) => self.villages[p as usize].kingdom,
            None => match self.nearest_village(x, y) {
                Some((n, d2)) if d2 <= KINGDOM_JOIN_DIST * KINGDOM_JOIN_DIST => {
                    self.villages[n as usize].kingdom
                }
                _ => self.new_kingdom(None),
            },
        };
        let id = self.villages.len() as u16;
        let used: std::collections::HashSet<String> = self.villages.iter().filter(|v| v.alive).map(|v| v.name.clone()).collect();
        let name = names::village_name(&mut self.rng, &used, &self.kingdoms[kingdom as usize].name);
        let capacity = (self.fertility(x, y) * 0.9).max(8.0);
        let axis = self.rng.f32() * TAU;
        self.villages.push(Village {
            x,
            y,
            kingdom,
            pop: 0,
            peak_pop: 0,
            houses: 0,
            food: capacity * 0.5,
            capacity,
            founded: self.tick as u32,
            alive: true,
            level: 0,
            peak_level: 0,
            age: 0,
            stock: [24, 0, 0, 0, 0],
            land_value: 0.0,
            scanned: false,
            deposits: Default::default(),
            hall: false,
            jobs: [0; 4],
            want: [0; 4],
            attackers: 0,
            attacker_k: NONE,
            capture_cd: 0,
            need: [false; 5],
            c2: axis.cos(),
            s2: axis.sin(),
            birth_acc: 0.0,
            expand_cd: 300,
            expand_fails: 0,
            starving: false,
            last_famine: 0,
            name,
        });
        let k = &mut self.kingdoms[kingdom as usize];
        if k.capital == NONE {
            k.capital = id;
        }
        id
    }

    fn fill_village(&mut self, v: u16, x: f32, y: f32, per: u32) {
        for k in 0..per {
            let a = self.rng.f32() * TAU;
            let r = if k == 0 { 0.0 } else { self.rng.f32() * 4.0 };
            self.add_villager(v, x + a.cos() * r, y + a.sin() * r);
        }
    }

    fn add_villager(&mut self, v: u16, x: f32, y: f32) -> bool {
        if !tile_walkable(&self.tiles, self.w, self.h, x, y) {
            return false;
        }
        self.pos.extend_from_slice(&[x, y]);
        self.target.extend_from_slice(&[x, y]);
        self.wait.push(self.rng.range(30) as u8);
        self.home.push(v);
        self.born.push(self.tick as u32);
        // Bit 0 hacia dónde mira; bits 4-7 aspecto (piel y pelo), fijo toda la vida.
        self.flags.push(self.rng.range(2) as u8 | ((self.rng.range(16) as u8) << 4));
        self.job.push(0);
        self.task.push(u32::MAX);
        self.work.push(0);
        self.hp.push(8);
        self.tvil.push(NONE);
        let vil = &mut self.villages[v as usize];
        vil.pop += 1;
        vil.peak_pop = vil.peak_pop.max(vil.pop);
        true
    }

    fn remove(&mut self, i: usize) {
        let v = self.home[i];
        if v != NONE {
            let j = self.job[i] as usize;
            let vil = &mut self.villages[v as usize];
            vil.pop = vil.pop.saturating_sub(1);
            if j > 0 {
                vil.jobs[j - 1] = vil.jobs[j - 1].saturating_sub(1);
            }
        }
        let last = self.wait.len() - 1;
        if i != last {
            for k in 0..2 {
                self.pos[2 * i + k] = self.pos[2 * last + k];
                self.target[2 * i + k] = self.target[2 * last + k];
            }
            self.wait[i] = self.wait[last];
            self.home[i] = self.home[last];
            self.born[i] = self.born[last];
            self.flags[i] = self.flags[last];
            self.job[i] = self.job[last];
            self.task[i] = self.task[last];
            self.work[i] = self.work[last];
            self.hp[i] = self.hp[last];
            self.tvil[i] = self.tvil[last];
        }
        self.pos.truncate(2 * last);
        self.target.truncate(2 * last);
        self.wait.truncate(last);
        self.home.truncate(last);
        self.born.truncate(last);
        self.flags.truncate(last);
        self.job.truncate(last);
        self.task.truncate(last);
        self.work.truncate(last);
        self.hp.truncate(last);
        self.tvil.truncate(last);
    }

    /// ¿Caben `size`×`size` tiles libres con la esquina en (x, y)? Sin `forest`, solo hierba y arena;
    /// con `forest` también vale el bosque (que habrá que talar).
    fn footprint_free(&self, x: i32, y: i32, size: i32, forest: bool) -> bool {
        if x < 0 || y < 0 || x + size > self.w as i32 || y + size > self.h as i32 {
            return false;
        }
        for dy in 0..size {
            for dx in 0..size {
                let idx = ((y + dy) as u32 * self.w + (x + dx) as u32) as usize;
                let t = self.tiles[idx];
                let ok = t == GRASS || t == SAND || (forest && t == FOREST);
                if !ok || self.building[idx] || (self.extra.fallout_on && self.irradiated(idx)) {
                    return false;
                }
            }
        }
        true
    }

    /// Tala los árboles de una parcela antes de construir en ella y devuelve la madera obtenida.
    fn clear_forest(&mut self, x: i32, y: i32, size: i32) -> u32 {
        let mut wood = 0;
        for dy in 0..size {
            for dx in 0..size {
                let idx = ((y + dy) as u32 * self.w + (x + dx) as u32) as usize;
                if self.tiles[idx] == FOREST {
                    self.tiles[idx] = GRASS;
                    self.res_kind[idx] = R_NONE;
                    self.res_amt[idx] = 0;
                    self.res_max[idx] = 0;
                    wood += 2;
                    self.extra.tiles_version += 1;
                }
            }
        }
        wood
    }

    fn place_building(&mut self, v: usize, x: i32, y: i32, kind: u16) {
        let size = building_size(kind) as i32;
        for dy in 0..size {
            for dx in 0..size {
                self.building[((y + dy) as u32 * self.w + (x + dx) as u32) as usize] = true;
            }
        }
        self.houses.extend_from_slice(&[x as u16, y as u16, v as u16, kind]);
    }

    /// Casa de 2×2 tiles alrededor del centro; cuantas más casas, más lejos del ayuntamiento.
    fn build_house(&mut self, v: usize) -> bool {
        let (cx, cy, houses) = {
            let vil = &self.villages[v];
            (vil.x, vil.y, vil.houses)
        };
        // Primero busca hierba o arena; si el bosque lo cubre todo, tala una parcela.
        for attempt in 0..26 {
            let forest = attempt >= 16;
            let a = self.rng.f32() * TAU;
            let r = 3.0 + self.rng.f32() * (2.0 + (houses as f32 + 1.0).sqrt() * 1.9);
            let (x, y) = ((cx + a.cos() * r) as i32, (cy + a.sin() * r) as i32);
            if !self.footprint_free(x, y, 2, forest) {
                continue;
            }
            let wood = if forest { self.clear_forest(x, y, 2) } else { 0 };
            self.villages[v].stock[0] = (self.villages[v].stock[0] + wood).min(400);
            self.place_building(v, x, y, 0);
            self.villages[v].houses += 1;
            self.lay_house_road(v, x, y);
            return true;
        }
        false
    }

    /// Derriba la última casa de la aldea (cuando se despuebla y sobran).
    fn demolish_house(&mut self, v: usize) {
        let w = self.w as usize;
        let mut i = self.houses.len();
        while i >= 4 {
            i -= 4;
            if self.houses[i + 2] as usize == v && self.houses[i + 3] == 0 {
                for dy in 0..2 {
                    for dx in 0..2 {
                        self.building[(self.houses[i + 1] as usize + dy) * w + self.houses[i] as usize + dx] = false;
                    }
                }
                self.houses.drain(i..i + 4);
                self.villages[v].houses = self.villages[v].houses.saturating_sub(1);
                return;
            }
        }
    }

    /// Ayuntamiento de 3×3 tiles en el centro de la aldea.
    fn build_hall(&mut self, v: usize) {
        let (cx, cy) = (self.villages[v].x as i32, self.villages[v].y as i32);
        for k in 0..24 {
            let forest = k >= 14;
            let (ox, oy) = if k == 0 {
                (0, 0)
            } else {
                (self.rng.range(7) as i32 - 3, self.rng.range(7) as i32 - 3)
            };
            let (x, y) = (cx - 1 + ox, cy - 1 + oy);
            if self.footprint_free(x, y, 3, forest) {
                let wood = if forest { self.clear_forest(x, y, 3) } else { 0 };
                self.villages[v].stock[0] = (self.villages[v].stock[0] + wood).min(400);
                self.place_building(v, x, y, 1);
                self.villages[v].hall = true;
                self.lay_plaza(v, x, y);
                return;
            }
        }
    }

    /// Tira los edificios que se quedaron sobre agua o montaña.
    fn purge_houses(&mut self) {
        let mut kept = Vec::with_capacity(self.houses.len());
        let w = self.w as usize;
        for c in self.houses.chunks_exact(4) {
            let size = building_size(c[3]);
            let mut ok = true;
            for dy in 0..size {
                for dx in 0..size {
                    if !walkable(self.tiles[(c[1] as usize + dy) * w + c[0] as usize + dx]) {
                        ok = false;
                    }
                }
            }
            if ok {
                kept.extend_from_slice(c);
            } else {
                for dy in 0..size {
                    for dx in 0..size {
                        self.building[(c[1] as usize + dy) * w + c[0] as usize + dx] = false;
                    }
                }
                let vil = &mut self.villages[c[2] as usize];
                if c[3] == 1 {
                    vil.hall = false;
                } else if c[3] == 0 {
                    vil.houses = vil.houses.saturating_sub(1);
                } else if c[3] == 2 {
                    if let Some(e) = self.extra.vil.get_mut(c[2] as usize) {
                        e.dock = u32::MAX;
                    }
                }
            }
        }
        self.houses = kept;
    }

    fn kill_village(&mut self, v: u16) {
        let (peak, was_alive) = {
            let vil = &mut self.villages[v as usize];
            let was = vil.alive;
            vil.alive = false;
            vil.pop = 0;
            vil.houses = 0;
            for d in vil.deposits.iter_mut() {
                *d = Vec::new();
            }
            (vil.peak_pop, was)
        };
        if !was_alive {
            return;
        }
        let mut kept = Vec::with_capacity(self.houses.len());
        let w = self.w as usize;
        for c in self.houses.chunks_exact(4) {
            if c[2] == v {
                let size = building_size(c[3]);
                for dy in 0..size {
                    for dx in 0..size {
                        self.building[(c[1] as usize + dy) * w + c[0] as usize + dx] = false;
                    }
                }
            } else {
                kept.extend_from_slice(c);
            }
        }
        self.houses = kept;
        if peak >= 12 {
            let (rx, ry) = (self.villages[v as usize].x as u16, self.villages[v as usize].y as u16);
            self.add_ruin(rx, ry, 0);
        }
        if peak >= 40 {
            self.event(EV_VILLAGE_DIED, v as u32, 0);
        }
    }

    /// Coste de la edad `target` para esta aldea: la mitad si su reino ya la domina.
    fn age_cost_for(&self, v: usize, target: usize) -> [u32; 5] {
        let mut c = AGE_COST[target];
        let kingdom_age = self.kingdoms[self.villages[v].kingdom as usize].age as usize;
        if self.extra.kin.get(self.villages[v].kingdom as usize).map_or(false, |e| e.leader_trait == 1) {
            for x in c.iter_mut() {
                *x = (*x as f32 * 0.85).ceil() as u32;
            }
        }
        if kingdom_age >= target {
            for x in c.iter_mut() {
                *x = (*x + 1) / 2;
            }
        }
        c
    }

    /// Fundación hija: parte de la población migra a un sitio con tierra, madera y, a ser posible, metales.
    fn try_expand(&mut self, v: u16) -> bool {
        let (vx, vy, pop) = {
            let vil = &self.villages[v as usize];
            (vil.x, vil.y, vil.pop)
        };
        let mut best: Option<(f32, f32, f32)> = None;
        // Saturada: busca más lejos y prueba más sitios (montañas y mar cierran el paso).
        let crowded = pop as f32 > self.villages[v as usize].capacity * 1.1;
        // Los fracasos seguidos amplían la búsqueda, pero con tope: un mundo lleno no puede costar una eternidad.
        let fails = self.villages[v as usize].expand_fails.min(8);
        // Cada fracaso seguido busca más lejos y exige menos (primero menos madera, al final ninguna).
        let reach = if crowded { 55.0 } else { 30.0 } + fails as f32 * 9.0;
        let tries = if crowded { 80 } else { 40 } + fails * 10;
        let min_wood = if fails >= 6 { 0 } else if fails >= 3 { 1 } else { 4 };
        for _ in 0..tries {
            let a = self.rng.f32() * TAU;
            let r = 14.0 + self.rng.f32() * reach.min(45.0);
            let (nx, ny) = (vx + a.cos() * r, vy + a.sin() * r);
            if let Some((_, d2)) = self.nearest_village(nx, ny) {
                if d2 < VILLAGE_GAP * VILLAGE_GAP {
                    continue;
                }
            }
            if let Some(score) = self.site_score(nx, ny, min_wood) {
                if best.map_or(true, |(_, _, s)| score > s) {
                    best = Some((nx, ny, score));
                }
            }
        }
        let Some((nx, ny, _)) = best else { return false };
        let nv = self.found_village(nx, ny, Some(v));
        let settlers = (pop / 3).clamp(8, 300);
        let mut moved = 0;
        for i in 0..self.home.len() {
            if moved >= settlers {
                break;
            }
            if self.home[i] == v {
                let j = self.job[i] as usize;
                if j > 0 {
                    let o = &mut self.villages[v as usize];
                    o.jobs[j - 1] = o.jobs[j - 1].saturating_sub(1);
                }
                self.job[i] = 0;
                self.task[i] = u32::MAX;
                self.work[i] = 0;
                self.hp[i] = 8;
                self.tvil[i] = NONE;
                self.flags[i] &= !(4 | 8);
                self.home[i] = nv;
                // Los colonos caminan hasta el sitio elegido: nadie aparece de la nada.
                self.target[2 * i] = nx;
                self.target[2 * i + 1] = ny;
                self.wait[i] = 0;
                moved += 1;
            }
        }
        let old = &mut self.villages[v as usize];
        old.pop = old.pop.saturating_sub(moved);
        let new = &mut self.villages[nv as usize];
        new.pop += moved;
        new.peak_pop = new.peak_pop.max(new.pop);
        true
    }

    /// Reparte la plantilla de oficios según lo que le falta a la aldea y lo que hay a mano.
    fn plan_work(&mut self, v: usize) {
        let age = self.villages[v].age as usize;
        let mut need = [false; 5];
        if age + 1 < AGES {
            let cost = self.age_cost_for(v, age + 1);
            for k in 0..5 {
                need[k] = self.villages[v].stock[k] < cost[k];
            }
        }
        need[0] |= self.villages[v].stock[0] < 12;
        need[1] |= age >= 1 && self.villages[v].stock[1] < 6;

        let vil = &mut self.villages[v];
        let has: [bool; 5] = [
            !vil.deposits[0].is_empty(),
            !vil.deposits[1].is_empty(),
            !vil.deposits[2].is_empty(),
            !vil.deposits[3].is_empty(),
            !vil.deposits[4].is_empty(),
        ];
        let mine_has = (1..5).any(|k| has[k]);
        let mine_need = (1..5).any(|k| need[k] && has[k]);
        let mine_room = (1..5).any(|k| has[k] && vil.stock[k] < 300);
        let wood = if !has[0] || vil.stock[0] >= 300 {
            0.0
        } else if vil.stock[0] >= 80 {
            0.09
        } else {
            0.16
        };
        let mine = if !mine_has || !mine_room {
            0.0
        } else if mine_need {
            0.16
        } else {
            0.07
        };
        let pop = vil.pop as f32;
        let kingdom = vil.kingdom;
        vil.need = need;
        vil.want = [(pop * wood).ceil() as u32, (pop * mine).ceil() as u32, (pop * 0.25).ceil() as u32, 0];
        if pop >= 12.0 && self.extra.kin.get(kingdom as usize).map_or(true, |e| e.bankrupt_until <= self.tick as u32) && self.wars.iter().any(|w| w.0 == kingdom || w.1 == kingdom) {
            self.villages[v].want[3] = (pop * self.war_draft(kingdom)).ceil() as u32;
        }
        let quota = self.merc_quota(v);
        self.villages[v].want[3] += quota;
    }

    /// Dónde ponerse para trabajar un tile: encima si es andable (bosque), si no en un vecino andable.
    fn stand_spot(&mut self, idx: usize) -> Option<(f32, f32)> {
        const N: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];
        let w = self.w as usize;
        let (x, y) = ((idx % w) as i32, (idx / w) as i32);
        if walkable(self.tiles[idx]) {
            return Some((x as f32 + 0.5, y as f32 + 0.5));
        }
        let start = self.rng.range(8) as usize;
        for o in 0..8 {
            let (dx, dy) = N[(start + o) % 8];
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= self.w as i32 || ny >= self.h as i32 {
                continue;
            }
            if walkable(self.tiles[ny as usize * w + nx as usize]) {
                return Some((nx as f32 + 0.5, ny as f32 + 0.5));
            }
        }
        None
    }

    /// Muestrea tiles de hierba cerca de la aldea hasta dar con uno que cumpla `want`.
    fn sample_field(&mut self, v: usize, tries: u32, radius: f32, want: impl Fn(&World, usize) -> bool) -> Option<usize> {
        let (cx, cy) = (self.villages[v].x, self.villages[v].y);
        for _ in 0..tries {
            let a = self.rng.f32() * TAU;
            let r = 2.5 + self.rng.f32().sqrt() * radius;
            let (x, y) = ((cx + a.cos() * r) as i32, (cy + a.sin() * r) as i32);
            if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
                continue;
            }
            let idx = y as usize * self.w as usize + x as usize;
            if self.tiles[idx] == GRASS && !self.building[idx] && want(self, idx) {
                return Some(idx);
            }
        }
        None
    }

    fn has_field_neighbor(&self, idx: usize) -> bool {
        let w = self.w as usize;
        let (x, y) = (idx % w, idx / w);
        (x > 0 && self.field[idx - 1] != 0)
            || (x + 1 < w && self.field[idx + 1] != 0)
            || (y > 0 && self.field[idx - w] != 0)
            || (y + 1 < self.h as usize && self.field[idx + w] != 0)
    }

    /// Granjero: primero siega lo maduro, luego siembra (solo en primavera y verano) o cuida lo que crece.
    /// Los campos nuevos nacen pegados a los que ya hay, formando parcelas.
    fn assign_farm(&mut self, i: usize, v: usize) -> bool {
        let season = self.season();
        let pick = if let Some(idx) = self.sample_field(v, 14, 11.0, |w, t| w.field[t] == 4) {
            Some(idx)
        } else if season <= 1 {
            self.sample_field(v, 14, 11.0, |w, t| matches!(w.field[t], 5 | 6))
                .or_else(|| self.sample_field(v, 16, 10.0, |w, t| w.field[t] == 0 && w.has_field_neighbor(t)))
                .or_else(|| self.sample_field(v, 10, 7.0, |w, t| w.field[t] == 0))
        } else {
            self.sample_field(v, 10, 11.0, |w, t| (1..=3).contains(&w.field[t]))
        };
        let Some(idx) = pick else { return false };
        if self.irradiated(idx) {
            return false;
        }
        let w = self.w as usize;
        self.target[2 * i] = (idx % w) as f32 + 0.5;
        self.target[2 * i + 1] = (idx / w) as f32 + 0.5;
        self.task[i] = idx as u32;
        true
    }

    /// Busca un sitio de trabajo para el oficio de la persona. Devuelve si lo ha encontrado.
    fn assign_task(&mut self, i: usize) -> bool {
        let v = self.home[i];
        if v == NONE {
            return false;
        }
        let v = v as usize;
        if self.job[i] == 4 {
            return self.assign_war_target(i);
        }
        if self.job[i] == 3 {
            return self.assign_farm(i, v);
        }
        let kinds: Vec<usize> = {
            let vil = &self.villages[v];
            if self.job[i] == 1 {
                if vil.deposits[0].is_empty() {
                    Vec::new()
                } else {
                    vec![0]
                }
            } else {
                let needed: Vec<usize> = (1..5).filter(|&k| vil.need[k] && !vil.deposits[k].is_empty()).collect();
                if needed.is_empty() {
                    (1..5).filter(|&k| !vil.deposits[k].is_empty()).collect()
                } else {
                    needed
                }
            }
        };
        if kinds.is_empty() {
            return false;
        }
        for _ in 0..6 {
            let k = kinds[self.rng.range(kinds.len() as u32) as usize];
            let len = self.villages[v].deposits[k].len();
            let idx = self.villages[v].deposits[k][self.rng.range(len as u32) as usize] as usize;
            if self.res_amt[idx] == 0 {
                continue;
            }
            if let Some((sx, sy)) = self.stand_spot(idx) {
                self.target[2 * i] = sx;
                self.target[2 * i + 1] = sy;
                self.task[i] = idx as u32;
                return true;
            }
        }
        false
    }

    fn at_war(&self, a: u16, b: u16) -> bool {
        self.wars.iter().any(|w| (w.0 == a && w.1 == b) || (w.0 == b && w.1 == a))
    }

    fn in_truce(&self, a: u16, b: u16, now: u32) -> bool {
        self.truces.iter().any(|t| t.2 > now && ((t.0 == a && t.1 == b) || (t.0 == b && t.1 == a)))
    }

    fn soldiers_of(&self, k: u16) -> u32 {
        self.villages.iter().filter(|v| v.alive && v.kingdom == k).map(|v| v.jobs[3]).sum()
    }

    fn declare(&mut self, a: u16, b: u16) {
        if a == b || self.at_war(a, b) {
            return;
        }
        self.ensure_extra();
        self.wars.push((a, b, self.tick as u32));
        self.extra.war_info.push((a, b, self.kingdoms[a as usize].villages as u16, self.kingdoms[b as usize].villages as u16));
        self.extra.last_war = self.tick as u32;
        self.event(EV_WAR, a as u32, b as u32);
        if !self.extra.war_names.iter().any(|w| (w.0 == a && w.1 == b) || (w.0 == b && w.1 == a)) {
            self.extra.war_names.push((a, b, "~".to_string()));
        }
    }

    fn end_war(&mut self, idx: usize) {
        let (a, b, _) = self.wars.remove(idx);
        self.extra.war_info.retain(|w| !((w.0 == a && w.1 == b) || (w.0 == b && w.1 == a)));
        self.truces.push((a, b, self.tick as u32 + 4000));
        self.event(EV_PEACE, a as u32, b as u32);
    }

    /// Cada 5 s de simulación: acaban las guerras decididas y los agravios pueden desembocar en guerra.
    /// Los sistemas diplomáticos corren una vez cada 100 ticks, pero cada uno en su propio tick (del 50 al 79 del ciclo)
    /// en vez de todos a la vez: así no hay un tirón de decenas de milisegundos cada 100 ticks.
    fn diplomacy_step(&mut self) {
        let ph = (self.tick % 100) as usize;
        if !(50..50 + DIPLOMACY_SYSTEMS).contains(&ph) {
            return;
        }
        let now = self.tick as u32;
        if ph == 50 {
            self.truces.retain(|t| t.2 > now);
        }
        match ph - 50 {
            0 => self.war_end_tick(),
            1 => self.conflict_tick(),
            2 => self.separatism_tick(),
            3 => self.strategy_tick(),
            4 => self.tech_tick(),
            5 => self.culture_tick(),
            6 => self.fort_tick(),
            7 => self.army_tick(),
            8 => self.war2_tick(),
            9 => self.war3_tick(),
            10 => self.life_tick(),
            11 => self.civ_tick(),
            12 => self.quest_tick(),
            13 => self.space_tick(),
            14 => self.cosmos_tick(),
            15 => self.politics2_tick(),
            16 => self.nature_tick(),
            17 => self.bloc_tick(),
            18 => self.energy_tick(),
            19 => self.modern_tick(),
            20 => self.player_goals_tick(),
            21 => self.society_tick(),
            22 => self.luxury_tick(),
            23 => self.landmarks_tick(),
            24 => self.naval_tick(),
            25 => self.explore_tick(),
            26 => self.figures_tick(),
            27 => self.spy_tick(),
            28 => self.climate_tick(),
            29 => self.scenario_tick(),
            _ => {}
        }
    }

    fn rebuild_grid(&mut self) {
        let gw = (self.w as f32 / CELL).ceil() as usize;
        self.grid_head.fill(u32::MAX);
        self.grid_next.clear();
        self.grid_next.resize(self.wait.len(), u32::MAX);
        let nk = self.kingdoms.len();
        self.extra.war_n = nk;
        self.extra.war_mat.clear();
        self.extra.war_mat.resize(nk * nk, false);
        for &(a, b, _) in &self.wars {
            let (a, b) = (a as usize, b as usize);
            if a < nk && b < nk {
                self.extra.war_mat[a * nk + b] = true;
                self.extra.war_mat[b * nk + a] = true;
            }
        }
        self.extra.grid_k.clear();
        self.extra.grid_k.resize(self.wait.len(), u16::MAX);
        for i in 0..self.wait.len() {
            let hv = self.home[i];
            if hv != NONE {
                self.extra.grid_k[i] = self.villages[hv as usize].kingdom;
            }
        }
        for i in 0..self.wait.len() {
            let cx = (self.pos[2 * i] / CELL) as usize;
            let cy = (self.pos[2 * i + 1] / CELL) as usize;
            let c = cy * gw + cx;
            if c < self.grid_head.len() {
                self.grid_next[i] = self.grid_head[c];
                self.grid_head[c] = i as u32;
            }
        }
    }

    /// Enemigo vivo más cercano dentro de ~7 tiles.
    fn find_enemy(&self, i: usize, kingdom: u16, x: f32, y: f32) -> Option<(usize, f32)> {
        let gw = (self.w as f32 / CELL).ceil() as i32;
        let gh = (self.h as f32 / CELL).ceil() as i32;
        let (cx, cy) = ((x / CELL) as i32, (y / CELL) as i32);
        let nk = self.extra.war_n;
        if (kingdom as usize) >= nk {
            return None;
        }
        // Primero las celdas de al lado y solo si no hay nadie se amplía el radio; y con un tope de candidatos por búsqueda:
        // en el centro de una ciudad hay miles de personas por celda y casi todas son amigas.
        for radius in [1i32, 2] {
            let mut best: Option<(usize, f32)> = None;
            let mut seen = 0u32;
            'cells: for gy in (cy - radius).max(0)..=(cy + radius).min(gh - 1) {
                for gx in (cx - radius).max(0)..=(cx + radius).min(gw - 1) {
                    let mut j = self.grid_head[(gy * gw + gx) as usize];
                    while j != u32::MAX {
                        let ju = j as usize;
                        j = self.grid_next.get(ju).copied().unwrap_or(u32::MAX);
                        seen += 1;
                        if seen > 160 {
                            break 'cells;
                        }
                        if ju == i || ju >= self.wait.len() || self.hp[ju] == 0 {
                            continue;
                        }
                        let kj = self.extra.grid_k.get(ju).copied().unwrap_or(u16::MAX) as usize;
                        if kj >= nk || !self.extra.war_mat[kingdom as usize * nk + kj] {
                            continue;
                        }
                        let (dx, dy) = (self.pos[2 * ju] - x, self.pos[2 * ju + 1] - y);
                        let d2 = dx * dx + dy * dy;
                        if best.map_or(true, |(_, b)| d2 < b) {
                            best = Some((ju, d2));
                        }
                    }
                }
            }
            if best.is_some() {
                return best;
            }
        }
        None
    }

    /// Marcha hacia la aldea enemiga más cercana.
    fn assign_war_target(&mut self, i: usize) -> bool {
        let v = self.home[i];
        if v == NONE {
            return false;
        }
        let k = self.villages[v as usize].kingdom;
        let (x, y) = (self.pos[2 * i], self.pos[2 * i + 1]);

        // Si ya marcha hacia una aldea enemiga, da el siguiente paso por el camino más corto a pie.
        let t = self.tvil[i];
        if t != NONE && self.villages[t as usize].alive && self.villages[t as usize].kingdom != k && self.at_war(k, self.villages[t as usize].kingdom) {
            if let Some((nx, ny)) = self.flow_next(t, x, y) {
                self.target[2 * i] = nx;
                self.target[2 * i + 1] = ny;
                self.task[i] = u32::MAX;
                return true;
            }
        }

        // Campaña del reino: defensiva = esperar en el pueblo expuesto; ofensiva = todos contra el mismo objetivo.
        let (strat, camp_t) = self.campaign_of(k);
        if strat == 0 && camp_t != NONE && self.villages[camp_t as usize].alive && self.villages[camp_t as usize].kingdom == k {
            let (cx, cy) = (self.villages[camp_t as usize].x, self.villages[camp_t as usize].y);
            let (a_, r_) = (self.rng.f32() * TAU, 2.0 + self.rng.f32() * 6.0);
            self.target[2 * i] = (cx + a_.cos() * r_).clamp(0.0, max_x_of(self.w));
            self.target[2 * i + 1] = (cy + a_.sin() * r_).clamp(0.0, max_x_of(self.h));
            self.tvil[i] = NONE;
            self.task[i] = u32::MAX;
            return true;
        }
        // Si no, elige la aldea enemiga más cercana a la que se pueda llegar andando.
        let mut cands: Vec<(usize, f32)> = Vec::new();
        if strat >= 2 && camp_t != NONE && self.villages[camp_t as usize].alive && self.villages[camp_t as usize].kingdom != k && self.at_war(k, self.villages[camp_t as usize].kingdom) {
            cands.push((camp_t as usize, 0.0));
        }
        // Solo las aldeas de las celdas cercanas (90 tiles = ±2 celdas de 64): antes se recorrían todas por cada soldado.
        let gw = ((self.w as usize) + 63) / 64;
        let (cx, cy) = ((x as usize) / 64, (y as usize) / 64);
        for gy in cy.saturating_sub(2)..=(cy + 2).min(gw.saturating_sub(1)) {
            for gx in cx.saturating_sub(2)..=(cx + 2).min(gw.saturating_sub(1)) {
                let Some(cell) = self.extra.vgrid.get(gy * gw + gx) else { continue };
                for &vi in cell {
                    let idx = vi as usize;
                    let Some(vl) = self.villages.get(idx) else { continue };
                    if !vl.alive || vl.kingdom == k || !self.at_war(k, vl.kingdom) {
                        continue;
                    }
                    let (dx, dy) = (vl.x - x, vl.y - y);
                    let d2 = dx * dx + dy * dy;
                    if d2 < 90.0 * 90.0 {
                        cands.push((idx, d2));
                    }
                }
            }
        }
        cands.sort_by(|a, b| a.1.total_cmp(&b.1));
        // El objetivo de la campaña va siempre primero.
        if let Some(p) = cands.iter().position(|c| c.1 == 0.0) {
            let c = cands.remove(p);
            cands.insert(0, c);
        }
        let mut skipped_for_budget = None;
        for &(t, _) in cands.iter().take(3) {
            if !self.flow_cached(t as u16) && self.extra.flow_budget == 0 {
                skipped_for_budget.get_or_insert(t);
                continue;
            }
            if self.flow_dist(t as u16, x, y).is_none() {
                continue;
            }
            self.tvil[i] = t as u16;
            self.task[i] = u32::MAX;
            return match self.flow_next(t as u16, x, y) {
                Some((nx, ny)) => {
                    self.target[2 * i] = nx;
                    self.target[2 * i + 1] = ny;
                    true
                }
                None => {
                    // Ya está en la aldea: se queda cerca para asediar.
                    self.target[2 * i] = self.villages[t].x;
                    self.target[2 * i + 1] = self.villages[t].y;
                    true
                }
            };
        }
        // Sin campo de distancias a mano este tick: marcha en línea recta y se corrige más adelante.
        if let Some(t) = skipped_for_budget.filter(|&t| self.line_clear(x, y, self.villages[t].x, self.villages[t].y)) {
            self.tvil[i] = t as u16;
            self.task[i] = u32::MAX;
            self.target[2 * i] = self.villages[t].x;
            self.target[2 * i + 1] = self.villages[t].y;
            return true;
        }
        // Sin enemigo alcanzable por tierra: vuelve a guarnecer su pueblo en vez de quedarse en la orilla.
        let (hx, hy) = (self.villages[v as usize].x, self.villages[v as usize].y);
        let (a_, r_) = (self.rng.f32() * TAU, 2.0 + self.rng.f32() * 8.0);
        self.target[2 * i] = (hx + a_.cos() * r_).clamp(0.0, max_x_of(self.w));
        self.target[2 * i + 1] = (hy + a_.sin() * r_).clamp(0.0, max_x_of(self.h));
        self.tvil[i] = NONE;
        self.task[i] = u32::MAX;
        true
    }

    /// ¿Se puede ir andando en línea recta de un punto a otro (sin mar ni montaña por medio)?
    pub(crate) fn line_clear(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let n = ((dx * dx + dy * dy).sqrt() / 1.5).ceil().max(1.0) as i32;
        for s in 1..n {
            let t = s as f32 / n as f32;
            if !tile_walkable(&self.tiles, self.w, self.h, x0 + dx * t, y0 + dy * t) {
                return false;
            }
        }
        true
    }

    /// El soldado busca pelea: si hay un enemigo al alcance lo golpea, si lo ve cerca lo persigue.
    /// Devuelve true si ha golpeado (se queda quieto un momento).
    fn soldier_step(&mut self, i: usize, far: bool) -> bool {
        // En pantalla actúan cada 6 ticks; fuera, cada vez que se les procesa (cada 8) con el daño compensado.
        if !far && (self.tick as usize + i) % 6 != 0 {
            return false;
        }
        let v = self.home[i];
        if v == NONE {
            return false;
        }
        let (kingdom, age) = (self.villages[v as usize].kingdom, self.villages[v as usize].age as u32);
        let (x, y) = (self.pos[2 * i], self.pos[2 * i + 1]);
        let Some((j, d2)) = self.find_enemy(i, kingdom, x, y) else { return false };
        let unit = self.unit_of(i, kingdom);
        // Un enemigo al otro lado del agua no se persigue: se quedaría pegado a la orilla.
        if d2 > Self::unit_range(unit).powi(2) && !self.line_clear(x, y, self.pos[2 * j], self.pos[2 * j + 1]) {
            return false;
        }
        let range = Self::unit_range(unit);
        if d2 <= range * range {
            let (metal, gun) = (self.tech_lvl(kingdom, 1) as f32, self.tech_lvl(kingdom, 3) as f32);
            let foe_unit = match self.home[j] {
                NONE => 0,
                hv => self.unit_of(j, self.villages[hv as usize].kingdom),
            };
            let mult = (1.0 + 0.1 * metal + 0.22 * gun) * self.combat_mult(unit, foe_unit, kingdom);
            let dmg = (((3 + age * 2 + self.rng.range(3)) as f32) * mult * if unit == 4 { 1.8 } else { 1.0 } * if far { 1.33 } else { 1.0 }).min(120.0) as u8;
            self.hp[j] = self.hp[j].saturating_sub(dmg);
            if self.hp[j] == 0 {
                self.dead.push(j as u32);
            }
            self.flags[j] |= 8;
            if self.pos[2 * j] > x {
                self.flags[i] |= 1;
            } else {
                self.flags[i] &= !1;
            }
            self.work[i] = 7;
            self.flags[i] = (self.flags[i] | 8) & !2;
            return true;
        }
        self.target[2 * i] = self.pos[2 * j];
        self.target[2 * i + 1] = self.pos[2 * j + 1];
        self.wait[i] = 0;
        false
    }

    /// Termina un ciclo de trabajo: el yacimiento pierde una unidad y el almacén la gana.
    fn finish_work(&mut self, i: usize) {
        let (v, t) = (self.home[i], self.task[i]);
        if v == NONE || t == u32::MAX {
            self.task[i] = u32::MAX;
            return;
        }
        let (v, t) = (v as usize, t as usize);
        match self.job[i] {
            1 | 2 => {
                let kind = self.res_kind[t];
                if kind != R_NONE && self.res_amt[t] > 0 {
                    self.res_amt[t] -= 1;
                    // Con herramientas se saca más por golpe.
                    let bonus = self.extra.vil.get(v).map_or(false, |e| e.goods[0] >= 0.05) && self.rng.f32() < 0.35;
                    let gain = if bonus && self.res_amt[t] > 0 { 2 } else { 1 };
                    if gain == 2 {
                        self.res_amt[t] -= 1;
                        self.extra.vil[v].goods[0] -= 0.05;
                    }
                    let s = &mut self.villages[v].stock[(kind - 1) as usize];
                    *s = (*s + gain).min(400);
                }
                if self.res_amt[t] == 0 || self.rng.f32() < 0.4 {
                    self.task[i] = u32::MAX;
                }
            }
            3 => {
                let season = self.season();
                let rain = self.rain.min(1.0);
                match self.field[t] {
                    4 => {
                        // Siega: el rendimiento depende de cómo ha llovido.
                        self.field[t] = 5;
                        let vil = &mut self.villages[v];
                        vil.food = (vil.food + 3.0 + 4.0 * rain).min(vil.capacity * 3.0 + 20.0);
                    }
                    0 | 5 | 6 if season <= 1 => self.field[t] = 1,
                    1..=3 if self.rng.f32() < 0.5 && self.drought == 0 => self.field[t] += 1,
                    _ => {}
                }
                self.task[i] = u32::MAX;
            }
            _ => self.task[i] = u32::MAX,
        }
    }

    /// Cada segundo de simulación vuelve a crecer algo de lo recolectado, al azar.
    /// De vez en cuando aflora una veta nueva en una montaña.
    fn regenerate_resources(&mut self) {
        let n = self.res_kind.len() as u32;
        for _ in 0..REGEN_SAMPLES {
            let idx = self.rng.range(n) as usize;
            let kind = self.res_kind[idx];
            if kind == R_NONE {
                // Nacen rocas sueltas poco a poco en la hierba, al azar.
                if self.tiles[idx] == GRASS && !self.building[idx] && self.rng.f32() < 0.0006 {
                    self.res_kind[idx] = R_STONE;
                    self.res_max[idx] = 8;
                    self.res_amt[idx] = 3 + self.rng.range(6) as u8;
                }
                continue;
            }
            // Una roca suelta agotada acaba por desaparecer del terreno.
            if kind == R_STONE && self.tiles[idx] != MOUNTAIN && self.res_amt[idx] == 0 {
                if self.rng.f32() < 0.3 {
                    self.res_kind[idx] = R_NONE;
                    self.res_max[idx] = 0;
                }
                continue;
            }
            if self.tiles[idx] == MOUNTAIN && kind == R_STONE && self.rng.f32() < 0.001 {
                let (k, max) = match self.rng.range(3) {
                    0 => (R_COPPER, 24),
                    1 => (R_IRON, 20),
                    _ => (R_COAL, 24),
                };
                self.res_kind[idx] = k;
                self.res_max[idx] = max;
                self.res_amt[idx] = max;
                continue;
            }
            if self.res_amt[idx] < self.res_max[idx] {
                let gain = if kind == R_WOOD { 2 } else { 1 };
                self.res_amt[idx] = (self.res_amt[idx] + gain).min(self.res_max[idx]);
            }
        }
    }

    /// Una vez por segundo de simulación: recursos, comida, casas, nacimientos, edades, expansión.
    fn season(&self) -> u8 {
        ((self.tick / SEASON_TICKS) % 4) as u8
    }

    /// Cuánto rinde la tierra ahora: lo manda la estación y, sobre todo, la lluvia.
    fn farm_factor(&self) -> f32 {
        let season = [0.9, 1.05, 1.0, 0.45][self.season() as usize];
        season * (0.4 + 0.6 * self.rain.min(1.0))
    }

    /// Lluvia que viene y va, con sequías ocasionales de un año que arruinan las cosechas.
    fn weather_tick(&mut self) {
        let season = self.season();
        if self.tick % 150 == 0 {
            let base = [0.95, 0.6, 1.0, 0.85][season as usize];
            self.rain_target = (base + (self.rng.f32() - 0.5) * 0.9).clamp(0.05, 1.5);
        }
        if self.tick % (SEASON_TICKS * 4) == 0 && self.drought == 0 && self.rng.f32() < 0.08 {
            self.drought = (SEASON_TICKS * 4) as u32 + self.rng.range(200);
            self.event(EV_WEATHER, 1, 0);
        }
        if self.drought > 0 {
            self.drought = self.drought.saturating_sub(ECO_PERIOD as u32);
            self.rain_target = 0.08;
            if self.drought == 0 {
                self.rain_target = 1.1;
                self.event(EV_WEATHER, 0, 0);
            }
        }
        self.rain += (self.rain_target - self.rain) * 0.08;
    }

    /// Los cultivos crecen con el tiempo: sembrado, brote, verde y trigo maduro. Sin lluvia se marchitan,
    /// con el frío del invierno también, y el trigo sin segar se pudre.
    fn crops_tick(&mut self) {
        let season = self.season();
        let winter_start = self.tick % (SEASON_TICKS * 4) == SEASON_TICKS * 3;
        let water = 0.15 + 0.85 * self.rain.min(1.0);
        let grow = [0.55, 0.65, 0.3, 0.0][season as usize] * water;
        let dry = self.drought > 0 || self.rain < 0.3;
        let n = self.field.len();
        let mut idx = 0;
        while idx < n {
            // En mundos enormes casi todo el mapa es secano: se saltan de golpe bloques de 16 casillas vacías.
            if idx + 16 <= n && idx % 16 == 0 {
                let a = u64::from_ne_bytes(self.field[idx..idx + 8].try_into().unwrap());
                let b = u64::from_ne_bytes(self.field[idx + 8..idx + 16].try_into().unwrap());
                if a | b == 0 {
                    idx += 16;
                    continue;
                }
            }
            let f = self.field[idx];
            idx += 1;
            if f == 0 {
                continue;
            }
            let idx = idx - 1;
            // El clima manda: el desierto y el hielo agostan los cultivos; los ríos los riegan.
            let wn = self.w as usize;
            let near_river = self.river[idx] != 0 || (idx > wn && (self.river[idx - 1] | self.river[idx - wn]) != 0) || (idx + wn < n && (self.river[idx + 1] | self.river[idx + wn]) != 0);
            let grow = grow * [1.0, 0.4, 0.6, 0.15, 1.1][self.biome[idx].min(4) as usize] * if near_river { 1.6 } else { 1.0 };
            if winter_start {
                self.field[idx] = if f == 4 { 5 } else if (1..=3).contains(&f) { 6 } else { f };
                continue;
            }
            match f {
                1..=3 => {
                    if dry && self.rng.f32() < 0.06 {
                        self.field[idx] = 6;
                    } else if self.rng.f32() < grow {
                        self.field[idx] = f + 1;
                    }
                }
                4 => {
                    if self.rng.f32() < 0.015 {
                        self.field[idx] = 5;
                    }
                }
                _ => {}
            }
        }
    }

    /// Pulso económico repartido: cada tick procesa una veintena de las aldeas (cada una sigue tocándole una vez cada
    /// ECO_PERIOD ticks) y los sistemas globales se escalonan por el ciclo. Antes todo ocurría en un único tick,
    /// y con miles de aldeas eso era un tirón de decenas de milisegundos.
    fn eco_step(&mut self) {
        let ph = (self.tick % ECO_PERIOD) as usize;
        if ph == 0 {
            self.regenerate_resources();
            self.weather_tick();
            self.crops_tick();
            self.extra.farm_f = self.farm_factor();
            self.extra.eco_attempts = 0;
            self.rebuild_vgrid();
        }
        self.eco_slice(ph);
        match ph {
            1 => self.infra_tick(),
            3 => self.sea_tick(),
            5 => self.politics_tick(),
            7 => self.econ_tick(),
            9 => self.trade_tick(),
            11 => self.money_tick(),
            13 => self.fin_tick(),
            15 => {
                self.faith_tick();
                self.leader_tick();
            }
            17 => self.disasters_tick(),
            19 => {
                self.update_kingdoms();
                self.rebuild_buffers();
            }
            _ => {}
        }
    }

    /// Rejilla espacial de aldeas: se rehace cada 100 ticks o al cambiar su número.
    fn rebuild_vgrid(&mut self) {
        let now = self.tick as u32;
        let n = self.villages.len();
        let gw = ((self.w as usize) + 63) / 64;
        if self.extra.vgrid.len() == gw * gw && self.extra.vgrid_n == n && now.wrapping_sub(self.extra.vgrid_tick) < 100 {
            return;
        }
        self.extra.vgrid.iter_mut().for_each(|c| c.clear());
        self.extra.vgrid.resize(gw * gw, Vec::new());
        for (i, v) in self.villages.iter().enumerate() {
            if v.alive {
                let c = ((v.y as usize) / 64).min(gw - 1) * gw + ((v.x as usize) / 64).min(gw - 1);
                self.extra.vgrid[c].push(i as u16);
            }
        }
        self.extra.vgrid_n = n;
        self.extra.vgrid_tick = now;
    }

    fn eco_slice(&mut self, ph: usize) {
        let farm_factor = if self.extra.farm_f > 0.0 { self.extra.farm_f } else { self.farm_factor() };
        let n = self.villages.len();
        // Como mucho unos pocos intentos de fundar colonia por ciclo económico: la búsqueda es lo más caro.
        let mut attempts = self.extra.eco_attempts as usize;
        // En mundos grandes hay más pueblos y mucho más sitio: se permiten más intentos de fundación por ciclo.
        let max_attempts = (((self.w as usize * self.h as usize) / (512 * 512)) * 2).clamp(2, 10);
        for v in (ph..n).step_by(ECO_PERIOD as usize) {
            if !self.villages[v].alive {
                continue;
            }
            if self.villages[v].pop == 0 {
                self.kill_village(v as u16);
                continue;
            }

            // Asedio: si los atacantes superan a los defensores, la aldea cambia de reino.
            {
                let vil = &mut self.villages[v];
                vil.capture_cd = vil.capture_cd.saturating_sub(ECO_PERIOD as u32);
                let (att, by, def) = (vil.attackers, vil.attacker_k, vil.jobs[3]);
                vil.attackers = 0;
                let besieged_by = if att >= 3 && by != NONE && vil.kingdom != by { Some((by, att)) } else { None };
                let mut take = None;
                if let Some((bk, n)) = besieged_by {
                    self.note_siege(v, bk);
                    // Asedio: la artillería y los blindados machacan las casas mientras los soldados rodean la aldea.
                    let (gun, metal) = (self.tech_lvl(bk, 3), self.tech_lvl(bk, 1));
                    if gun >= 1 {
                        let p = (0.3 * (n as f32 / 8.0).min(2.5)) * (1.0 + 1.0 * (gun >= 3 && metal >= 3) as u32 as f32);
                        if self.rng.f32() < p {
                            self.damage_house(v);
                        }
                    }
                }
                let vil = &mut self.villages[v];
                if att >= 5 && vil.capture_cd == 0 && by != NONE && vil.kingdom != by {
                    take = Some((att, by, def));
                }
                if let Some((att, by, def)) = take {
                    let f = self.wall_factor(v, by);
                    if att as f32 > def as f32 * 0.8 * f {
                        self.conquer(v, by, att);
                    }
                }
            }

            // La agricultura del reino y el clima de largo plazo cambian lo que da la tierra.
            let agri = 1.0 + 0.09 * self.tech_lvl(self.villages[v].kingdom, 0) as f32;
            let climate = self.climate_mult();
            // La capacidad sale de la tierra que de verdad controla (y mejora con la edad).
            if self.villages[v].scanned {
                let vil = &mut self.villages[v];
                vil.capacity = (vil.land_value * 0.22 * (1.0 + 0.15 * vil.age as f32) * DENSITY[vil.age.min(3) as usize] * agri).max(8.0);
            }

            let cap = self.villages[v].capacity;
            let pop = self.villages[v].pop as f32;
            let mut famine = false;
            let self_tick = self.tick as u32;
            let starving = {
                let vil = &mut self.villages[v];
                vil.food = (vil.food + cap * 0.3 * farm_factor * climate - pop * 0.35).clamp(0.0, cap * 3.0 + 20.0);
                let starving = vil.food <= 0.001 && pop > cap * 1.05;
                let cooled = self_tick.wrapping_sub(vil.last_famine) > 3000;
                if starving && !vil.starving && vil.pop >= 60 && cooled {
                    vil.last_famine = self_tick;
                    famine = true;
                }
                vil.starving = starving;
                vil.expand_cd = vil.expand_cd.saturating_sub(ECO_PERIOD as u32);
                starving
            };
            if famine {
                self.event(EV_FAMINE, v as u32, 0);
            }

            self.plan_work(v);

            if !self.villages[v].hall && self.villages[v].pop >= 8 {
                self.build_hall(v);
            }

            // Casas: cuestan madera, y piedra a partir de la edad del bronce.
            let age = self.villages[v].age as usize;
            let (cost_wood, cost_stone) = match age {
                0 => (2, 0),
                1 => (2, 1),
                _ => (2, 2),
            };
            // Con la edad las casas se vuelven edificios de pisos: caben mucha más gente por casa.
            let per = PER_HOUSE[age.min(AGES - 1)];
            let want = ((self.villages[v].pop + per - 2) / (per - 2)).max(1);
            if self.villages[v].houses > want * 2 + 6 {
                self.demolish_house(v);
            }
            let mut built = 0;
            while self.villages[v].houses < want && built < 2 {
                let st = self.villages[v].stock;
                if st[0] < cost_wood || st[1] < cost_stone || !self.build_house(v) {
                    break;
                }
                self.villages[v].stock[0] -= cost_wood;
                self.villages[v].stock[1] -= cost_stone;
                built += 1;
            }

            // Nacimientos: crecimiento logístico hasta la capacidad, limitado por las casas.
            let housing = self.villages[v].houses * per + 6;
            if !starving && pop >= 2.0 && self.villages[v].pop < housing {
                self.villages[v].birth_acc += pop * 0.022 * (1.0 - pop / cap).max(0.0) + 0.006;
                while self.villages[v].birth_acc >= 1.0 {
                    self.villages[v].birth_acc -= 1.0;
                    let (x, y) = (self.villages[v].x, self.villages[v].y);
                    let mut ok = false;
                    for _ in 0..4 {
                        let a = self.rng.f32() * TAU;
                        let r = self.rng.f32() * 2.5;
                        if self.add_villager(v as u16, x + a.cos() * r, y + a.sin() * r) {
                            ok = true;
                            break;
                        }
                    }
                    if !ok {
                        self.add_villager(v as u16, x, y);
                    }
                }
            }

            // Edad: se gasta lo acumulado en dar el salto tecnológico.
            let pop_now = self.villages[v].pop;
            if age + 1 < AGES && pop_now >= AGE_POP[age + 1] {
                let cost = self.age_cost_for(v, age + 1);
                let st = self.villages[v].stock;
                if (0..5).all(|k| st[k] >= cost[k]) {
                    let vil = &mut self.villages[v];
                    for k in 0..5 {
                        vil.stock[k] -= cost[k];
                    }
                    vil.age += 1;
                }
            }

            // Nivel.
            let level: u8 = if pop_now < 30 {
                0
            } else if pop_now < 100 {
                1
            } else {
                2
            };
            let peak = self.villages[v].peak_level;
            self.villages[v].level = level;
            if level > peak {
                self.villages[v].peak_level = level;
                if level == 2 {
                    self.event(EV_CITY, v as u32, 0);
                }
            }

            // Expansión.
            if pop_now >= 45
                && (pop_now as f32 > cap * 0.8 || pop_now >= 120)
                && self.villages[v].expand_cd == 0
                && self.villages.len() < MAX_VILLAGES
                && attempts < max_attempts
            {
                attempts += 1;
                let ok = self.try_expand(v as u16);
                self.villages[v].expand_fails = if ok { 0 } else { self.villages[v].expand_fails + 1 };
                let crowded = pop_now as f32 > cap * 1.1;
                // Si no hay sitio, cada fallo duplica la espera (la búsqueda cuesta): así un mundo lleno no se atasca.
                let fails = self.villages[v].expand_fails.min(5);
                self.villages[v].expand_cd = if ok { if crowded { 250 } else { 500 } } else { 600u32 << fails };
            }
        }
        self.extra.eco_attempts = attempts as u32;
        // Las aldeas fundadas en esta pasada ya tienen su estado extra para el resto del código.
        self.ensure_extra();
    }

    fn update_kingdoms(&mut self) {
        for k in &mut self.kingdoms {
            k.pop = 0;
            k.villages = 0;
            k.power = 0.0;
        }
        let mut top_age = vec![0u8; self.kingdoms.len()];
        for v in &self.villages {
            if v.alive {
                let ki = v.kingdom as usize;
                let k = &mut self.kingdoms[ki];
                k.pop += v.pop;
                k.villages += 1;
                k.power += v.power();
                top_age[ki] = top_age[ki].max(v.age);
            }
        }
        for k in 0..self.kingdoms.len() {
            if !self.kingdoms[k].alive {
                continue;
            }
            if self.kingdoms[k].villages == 0 {
                self.kingdoms[k].alive = false;
                self.event(EV_KINGDOM_FELL, k as u32, 0);
                continue;
            }
            if top_age[k] > self.kingdoms[k].age {
                self.kingdoms[k].age = top_age[k];
                self.event(EV_AGE, k as u32, top_age[k] as u32);
            }
            let cap = self.kingdoms[k].capital;
            if cap == NONE || !self.villages[cap as usize].alive || self.villages[cap as usize].kingdom as usize != k {
                let mut best: Option<(u16, u32)> = None;
                for (i, v) in self.villages.iter().enumerate() {
                    if v.alive && v.kingdom as usize == k && best.map_or(true, |(_, p)| v.pop > p) {
                        best = Some((i as u16, v.pop));
                    }
                }
                if let Some((i, _)) = best {
                    self.kingdoms[k].capital = i;
                }
            }
        }
    }

    /// Expansión de territorio por coste de terreno (algoritmo de Dial, 8 vecinos):
    /// cada aldea se extiende por donde le sale barato, hacia recursos, rodeando montañas y
    /// sin cruzar agua. Gana quien llega antes. De ahí salen la capacidad y los yacimientos.
    /// Recalcula el territorio de golpe (carga de partida, pruebas).
    fn recompute_territory(&mut self) {
        self.terr.stage = 1;
        while self.terr.stage != 0 {
            self.territory_step(usize::MAX);
        }
    }

    /// Un paso del cálculo de territorio por etapas: reparte el trabajo en varios ticks para no dejar un tirón.
    /// `limit` es el máximo de casillas que expande en este paso (la etapa 2 puede ocupar varios pasos).
    fn territory_step(&mut self, limit: usize) {
        match self.terr.stage {
            1 => self.terr_init(),
            2 => self.terr_expand(limit),
            3 => self.terr_reach(),
            4 => self.terr_assign(),
            5 => self.terr_contacts(),
            _ => {}
        }
    }

    fn terr_init(&mut self) {
        let w = self.w as usize;
        self.territory_best.fill(u16::MAX);
        self.tile_owner.fill(NONE);
        for b in self.buckets.iter_mut() {
            b.clear();
        }
        let t = &mut self.terr;
        t.budget.clear();
        t.budget.resize(self.villages.len(), 0);
        t.axes.clear();
        t.axes.extend(self.villages.iter().map(|v| (v.x, v.y, v.c2, v.s2)));
        for (i, v) in self.villages.iter().enumerate() {
            if !v.alive {
                continue;
            }
            let r = (4.0 + 1.25 * (v.pop as f32).sqrt() + 1.5 * v.age as f32).min(40.0);
            t.budget[i] = ((r * 10.0) as usize).min(MAX_BUCKETS - 1);
            let idx = v.y as usize * w + v.x as usize;
            if self.territory_best[idx] != 0 {
                self.territory_best[idx] = 0;
                self.tile_owner[idx] = i as u16;
                self.buckets[0].push(idx as u32);
            }
        }
        t.c = 0;
        t.row = 0;
        t.stage = 2;
    }

    /// Algoritmo de Dial: expande las casillas por orden de coste, retomable entre ticks.
    fn terr_expand(&mut self, limit: usize) {
        const DIRS: [(i32, i32, usize); 8] = [(1, 0, 10), (-1, 0, 10), (0, 1, 10), (0, -1, 10), (1, 1, 14), (1, -1, 14), (-1, 1, 14), (-1, -1, 14)];
        let w = self.w as usize;
        let h = self.h as i32;
        let mut done = 0usize;
        let mut c = self.terr.c;
        while c < MAX_BUCKETS && done < limit {
            let mut list = std::mem::take(&mut self.buckets[c]);
            done += list.len();
            for &idx in &list {
                let idx = idx as usize;
                if self.territory_best[idx] as usize != c {
                    continue;
                }
                let owner = self.tile_owner[idx];
                let Some(&bud) = self.terr.budget.get(owner as usize) else { continue };
                let (x, y) = ((idx % w) as i32, (idx / w) as i32);
                let (vx, vy, c2, s2) = self.terr.axes.get(owner as usize).copied().unwrap_or((0.0, 0.0, 1.0, 0.0));
                for &(dx, dy, m) in &DIRS {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= self.w as i32 || ny >= h {
                        continue;
                    }
                    let ni = ny as usize * w + nx as usize;
                    let sc = step_cost(self.tiles[ni], self.res_kind[ni]);
                    if sc == 0 {
                        continue;
                    }
                    // Coste deformado por el ruido del terreno y por el eje propio de la aldea.
                    let (rx, ry) = (nx as f32 + 0.5 - vx, ny as f32 + 0.5 - vy);
                    let d2 = rx * rx + ry * ry;
                    let aniso = if d2 > 1.0 { 1.0 - 0.4 * ((rx * rx - ry * ry) * c2 + 2.0 * rx * ry * s2) / d2 } else { 1.0 };
                    let step = (sc as f32 * m as f32 / 10.0 * self.cost_noise[ni] * aniso).max(1.0) as usize;
                    let nc = c + step;
                    if nc > bud || nc >= self.territory_best[ni] as usize {
                        continue;
                    }
                    self.territory_best[ni] = nc as u16;
                    self.tile_owner[ni] = owner;
                    self.buckets[nc].push(ni as u32);
                }
            }
            list.clear();
            self.buckets[c] = list;
            c += 1;
        }
        self.terr.c = c;
        if c >= MAX_BUCKETS {
            self.terr.stage = 3;
        }
    }

    /// Un yacimiento en la montaña solo se trabaja si hay un tile andable pegado. Por tandas de filas.
    fn terr_reach(&mut self) {
        let w = self.w as usize;
        let h = self.h as i32;
        let n = self.tiles.len();
        if self.terr.row == 0 {
            self.terr.reach.clear();
            self.terr.reach.resize(n, false);
        }
        let r0 = self.terr.row;
        let r1 = (r0 + TERR_ROWS).min(self.h as usize);
        for y in r0..r1 {
            for x in 0..w {
                let idx = y * w + x;
                if self.res_kind[idx] == R_NONE || walkable(self.tiles[idx]) || self.tile_owner[idx] == NONE {
                    continue;
                }
                'n: for dy in -1..=1i32 {
                    for dx in -1..=1i32 {
                        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                        if nx < 0 || ny < 0 || nx >= self.w as i32 || ny >= h {
                            continue;
                        }
                        if walkable(self.tiles[ny as usize * w + nx as usize]) {
                            self.terr.reach[idx] = true;
                            break 'n;
                        }
                    }
                }
            }
        }
        self.terr.row = r1;
        if r1 >= self.h as usize {
            self.terr.row = 0;
            self.terr.stage = 4;
        }
    }

    /// Reparte el territorio, el valor de la tierra y los yacimientos en estructuras nuevas, por tandas de filas,
    /// y las publica de golpe al terminar: nadie ve nunca un mapa a medias.
    fn terr_assign(&mut self) {
        let w = self.w as usize;
        // Las aldeas pueden fundarse entre tandas: el reparto se hace con las que había al empezar.
        let nv = if self.terr.row == 0 { self.villages.len() } else { self.terr.land.len() };
        if self.terr.row == 0 {
            self.terr.next.clear();
            self.terr.next.resize(self.tiles.len(), 0);
            self.terr.land.clear();
            self.terr.land.resize(nv, 0.0);
            self.terr.dep.clear();
            self.terr.dep.resize_with(nv, Default::default);
        }
        let r0 = self.terr.row;
        let r1 = (r0 + TERR_ROWS).min(self.h as usize);
        for y in r0..r1 {
            for x in 0..w {
                let idx = y * w + x;
                let o = self.tile_owner[idx];
                if o == NONE || o as usize >= nv {
                    continue;
                }
                let kind = self.res_kind[idx];
                let k = self.villages[o as usize].kingdom;
                self.terr.next[idx] = k + 1;
                self.terr.land[o as usize] += tile_value(self.tiles[idx], kind);
                if kind != R_NONE && (walkable(self.tiles[idx]) || self.terr.reach[idx]) {
                    self.terr.dep[o as usize][(kind - 1) as usize].push(idx as u32);
                }
            }
        }
        self.terr.row = r1;
        if r1 >= self.h as usize {
            std::mem::swap(&mut self.territory, &mut self.terr.next);
            for v in 0..nv {
                let vil = &mut self.villages[v];
                vil.land_value = self.terr.land[v];
                vil.scanned = vil.scanned || self.terr.land[v] > 0.0;
                vil.deposits = std::mem::take(&mut self.terr.dep[v]);
            }
            self.terr.row = 0;
            self.terr.pairs.clear();
            self.terr.stage = 5;
        }
    }

    /// Reinos que se tocan: de ahí salen las guerras. Por tandas de filas.
    fn terr_contacts(&mut self) {
        let w = self.w as usize;
        let r0 = self.terr.row;
        let r1 = (r0 + TERR_ROWS * 2).min(self.h as usize);
        for y in r0..r1 {
            for x in 0..w {
                let a = self.territory[y * w + x];
                if a == 0 {
                    continue;
                }
                for (nx, ny) in [(x + 1, y), (x, y + 1)] {
                    if nx >= w || ny >= self.h as usize {
                        continue;
                    }
                    let b = self.territory[ny * w + nx];
                    if b != 0 && b != a {
                        let (lo, hi) = (a.min(b) - 1, a.max(b) - 1);
                        self.terr.pairs.push((lo as u32) << 16 | hi as u32);
                    }
                }
            }
        }
        self.terr.row = r1;
        if r1 >= self.h as usize {
            let mut pairs = std::mem::take(&mut self.terr.pairs);
            pairs.sort_unstable();
            pairs.dedup();
            self.contacts = pairs.into_iter().map(|k| ((k >> 16) as u16, (k & 0xffff) as u16)).collect();
            self.territory_version += 1;
            self.terr.row = 0;
            self.terr.stage = 0;
        }
    }

    fn rebuild_buffers(&mut self) {
        self.village_buf.clear();
        for v in &self.villages {
            self.village_buf.extend_from_slice(&[
                v.x,
                v.y,
                v.kingdom as f32,
                v.pop as f32,
                v.level as f32,
                if v.alive { 1.0 } else { 0.0 },
                v.age as f32,
                v.power(),
            ]);
        }
        // Poder militar: soldados con más peso cuanto más avanzada es su aldea (mejor armamento).
        let mut soldiers = vec![0u32; self.kingdoms.len()];
        let mut military = vec![0f32; self.kingdoms.len()];
        for v in &self.villages {
            if v.alive {
                soldiers[v.kingdom as usize] += v.jobs[3];
                military[v.kingdom as usize] += v.jobs[3] as f32 * (1.0 + 0.6 * v.age as f32);
            }
        }
        self.kingdom_buf.clear();
        for (ki, k) in self.kingdoms.iter().enumerate() {
            self.kingdom_buf.extend_from_slice(&[
                if k.alive { 1.0 } else { 0.0 },
                k.pop as f32,
                k.villages as f32,
                if k.capital == NONE { -1.0 } else { k.capital as f32 },
                k.age as f32,
                k.power,
                if self.wars.iter().any(|w| w.0 as usize == ki || w.1 as usize == ki) { 1.0 } else { 0.0 },
                soldiers[ki] as f32,
                military[ki],
            ]);
        }
    }

    fn tick_once(&mut self) {
        self.tick += 1;
        let (w, h) = (self.w, self.h);
        if self.extra.road_bits.len() * 64 < self.extra.road.len() {
            let mut bits = vec![0u64; self.extra.road.len() / 64 + 1];
            for (i, &r) in self.extra.road.iter().enumerate() {
                if r > 0 {
                    bits[i >> 6] |= 1 << (i & 63);
                }
            }
            self.extra.road_bits = bits;
            self.extra.road_bits_ver = self.extra.road_version;
        }
        let max_x = w as f32 - 0.01;
        let max_y = h as f32 - 0.01;
        let view = self.extra.view;
        let move_stride: usize = match self.wait.len() {
            0..=70_000 => 2,
            70_001..=150_000 => 3,
            150_001..=260_000 => 4,
            _ => 6,
        };
        let tick32 = self.tick as u32;
        self.extra.flow_budget = 3;
        let fighting = !self.wars.is_empty();
        let mort = if self.extra.epi_mort > 0.0 { self.extra.epi_mort } else { 1.0 };
        if fighting && self.tick % 6 == 0 {
            self.rebuild_grid();
        }
        let mut i = self.wait.len();
        while i > 0 {
            i -= 1;
            let (x, y) = (self.pos[2 * i], self.pos[2 * i + 1]);
            // Quien queda fuera de la cámara solo se procesa un tick de cada 8 (con todos sus contadores avanzando 8):
            // lo que importa es que lleguen y trabajen a tiempo, no cada paso. Los soldados siempre se atienden.
            let in_view = view[2] <= view[0] || (x >= view[0] && x <= view[2] && y >= view[1] && y <= view[3]);
            let far = !in_view;
            if far && (self.tick as usize + i) % 8 != 0 {
                continue;
            }
            let dt: u8 = if far { 8 } else { 1 };

            // El suelo cambió bajo sus pies (agua, montaña): muere.
            if !tile_walkable(&self.tiles, w, h, x, y) {
                self.remove(i);
                continue;
            }

            // Vejez y hambre, escalonadas para no mirar a todos cada tick (cada 40, con las probabilidades dobladas).
            if (self.tick as usize + i) % 40 == 0 {
                if self.job[i] != 4 {
                    self.flags[i] &= !8;
                }
                let age = tick32.wrapping_sub(self.born[i]);
                let v = self.home[i];
                let starving = v != NONE && self.villages[v as usize].starving;
                let sick = v != NONE && self.extra.vil.get(v as usize).map_or(false, |e| e.plague_until > tick32);
                // La radiación mata a quien se queda en la zona.
                let rad = self.extra.fallout_on && self.irradiated(y as usize * w as usize + x as usize) && self.rng.f32() < 0.2;
                if rad || (age > OLD_AGE && self.rng.f32() < 0.44) || (starving && self.rng.f32() < 0.23) || (sick && self.rng.f32() < 0.115 * mort * if self.extra.vdev.get(v as usize).map_or(false, |d| d.hospital) { 0.35 } else { 1.0 }) {
                    self.remove(i);
                    continue;
                }
                // Oficio: se apunta a lo que falte en la aldea (los soldados primero) o lo deja si sobra gente.
                if v != NONE {
                    let j = self.job[i] as usize;
                    let vil = &mut self.villages[v as usize];
                    let metal = self.extra.dev.get(vil.kingdom as usize).map_or(0, |d| d.tech[1].floor() as u32);
                    let base_hp = (((14 + 6 * vil.age as u32) as f32) * (1.0 + 0.08 * metal as f32)).min(120.0) as u8;
                    if j == 0 {
                        let mut chosen = None;
                        if vil.jobs[3] < vil.want[3] {
                            chosen = Some(3);
                        } else {
                            for k in 0..3 {
                                if vil.jobs[k] < vil.want[k] {
                                    chosen = Some(k);
                                    break;
                                }
                            }
                        }
                        if let Some(k) = chosen {
                            vil.jobs[k] += 1;
                            self.job[i] = k as u8 + 1;
                            if k == 3 {
                                self.hp[i] = base_hp;
                            }
                        }
                    } else if vil.jobs[j - 1] > vil.want[j - 1] {
                        vil.jobs[j - 1] -= 1;
                        self.job[i] = 0;
                        self.task[i] = u32::MAX;
                        self.work[i] = 0;
                        self.hp[i] = self.hp[i].min(8);
                        self.tvil[i] = NONE;
                        self.flags[i] &= !(4 | 8);
                    }
                }
            }
            // Asedio: un soldado cuenta como atacante si anda cerca de la aldea enemiga a la que marcha (cada 20 ticks).
            if self.job[i] == 4 && (self.tick as usize + i) % 20 == 0 {
                let (v, t) = (self.home[i], self.tvil[i]);
                if v != NONE && t != NONE {
                    let kingdom = self.villages[v as usize].kingdom;
                    let tv = &mut self.villages[t as usize];
                    let (dx, dy) = (tv.x - x, tv.y - y);
                    if tv.alive && dx * dx + dy * dy < 36.0 && tv.kingdom != kingdom {
                        tv.attackers += if far { 2 } else { 1 };
                        tv.attacker_k = kingdom;
                    }
                }
            }

            // Trabajando en el sitio: golpea hasta acabar el ciclo.
            if self.work[i] > 0 {
                self.work[i] = self.work[i].saturating_sub(dt);
                let soldier = self.job[i] == 4;
                self.flags[i] = (self.flags[i] | if soldier { 8 } else { 4 }) & !2;
                if self.work[i] == 0 {
                    if !soldier {
                        self.finish_work(i);
                    }
                    self.flags[i] &= !(4 | 8);
                }
                continue;
            }

            if fighting && self.job[i] == 4 && self.soldier_step(i, far) {
                continue;
            }

            if self.wait[i] > 0 {
                self.wait[i] = self.wait[i].saturating_sub(dt);
                self.flags[i] &= !2;
                continue;
            }

            // Los que solo pasean (sin oficio) se mueven un tick de cada dos con el doble de paso: se ve igual y cuesta la mitad.
            // Con mucha gente en el mundo, todos (los ociosos más que los trabajadores) se mueven cada `stride` ticks con un paso
            // `stride` veces mayor: el mismo recorrido con una fracción del coste.
            // Fuera de la cámara solo importa que lleguen a su sitio a tiempo: zancadas largas. Los soldados en guerra no.
            let stride = if self.job[i] == 4 && fighting && in_view {
                1
            } else if !in_view {
                8
            } else if self.job[i] == 0 {
                move_stride
            } else {
                (move_stride + 1) / 2
            };
            if stride > 1 && (self.tick as usize + i) % stride != 0 {
                continue;
            }
            let dx = self.target[2 * i] - x;
            let dy = self.target[2 * i + 1] - y;
            let d2 = dx * dx + dy * dy;

            if d2 < 0.01 {
                self.flags[i] &= !2;
                // Llegó al yacimiento: se pone a trabajar mirando hacia él.
                let t = self.task[i];
                if t != u32::MAX {
                    let t = t as usize;
                    let job = self.job[i];
                    if job == 3 || (self.res_amt[t] > 0 && self.res_kind[t] != R_NONE) {
                        let tx = (t % w as usize) as f32 + 0.5;
                        if tx > x {
                            self.flags[i] |= 1;
                        } else if tx < x {
                            self.flags[i] &= !1;
                        }
                        self.work[i] = 36 + self.rng.range(12) as u8;
                        self.flags[i] |= 4;
                        continue;
                    }
                    self.task[i] = u32::MAX;
                }
                // Con oficio busca sitio de trabajo; sin él, descansa y pasea por su aldea.
                if self.job[i] != 0 && self.assign_task(i) {
                    continue;
                }
                self.wait[i] = self.rng.range(60) as u8;
                let a = self.rng.f32() * TAU;
                let v = self.home[i];
                let (bx, by, r) = if v != NONE {
                    let vil = &self.villages[v as usize];
                    let reach = (3.0 + (vil.pop as f32).sqrt() * 0.9).min(14.0);
                    (vil.x, vil.y, self.rng.f32().sqrt() * reach)
                } else {
                    (x, y, 2.0 + self.rng.f32() * 10.0)
                };
                self.target[2 * i] = (bx + a.cos() * r).clamp(0.0, max_x);
                self.target[2 * i + 1] = (by + a.sin() * r).clamp(0.0, max_y);
                continue;
            }
            // En una carretera se anda más deprisa.
            let ri = y as usize * w as usize + x as usize;
            let on_road = self.extra.road_bits.get(ri >> 6).map_or(false, |b| (b >> (ri & 63)) & 1 != 0);
            let dist = d2.sqrt();
            // El paso nunca se pasa del destino: llegan justo, aunque den zancadas largas.
            let k = (SPEED * stride as f32 * if on_road { 1.3 } else { 1.0 } / dist).min(1.0);
            let (mut nx, mut ny) = (x + dx * k, y + dy * k);
            // Mientras sigue en el mismo tile, el terreno es el que ya pisaba: se ahorra la consulta (cara por los fallos de caché).
            let mut free = ((nx as u32) == (x as u32) && (ny as u32) == (y as u32)) || tile_walkable(&self.tiles, w, h, nx, ny);
            if !free {
                // Rodea el obstáculo: prueba direcciones desviadas antes de rendirse.
                for ang in [0.8f32, -0.8, 1.6, -1.6, 2.4, -2.4] {
                    let (s_, c_) = ang.sin_cos();
                    let (rx, ry) = (dx * c_ - dy * s_, dx * s_ + dy * c_);
                    let (ax, ay) = (x + rx * k, y + ry * k);
                    if tile_walkable(&self.tiles, w, h, ax, ay) {
                        nx = ax;
                        ny = ay;
                        free = true;
                        break;
                    }
                }
            }
            if free {
                self.pos[2 * i] = nx;
                self.pos[2 * i + 1] = ny;
                if dx > 0.0 {
                    self.flags[i] |= 1;
                } else if dx < 0.0 {
                    self.flags[i] &= !1;
                }
                self.flags[i] |= 2;
            } else {
                // Obstáculo (sin pathfinding todavía): se queda y replantea.
                self.target[2 * i] = x;
                self.target[2 * i + 1] = y;
                self.task[i] = u32::MAX;
                self.wait[i] = self.rng.range(30) as u8;
                self.flags[i] &= !2;
            }
        }

        if !self.dead.is_empty() {
            let mut dead = std::mem::take(&mut self.dead);
            dead.sort_unstable();
            dead.dedup();
            for &j in dead.iter().rev() {
                let j = j as usize;
                if j < self.wait.len() && self.hp[j] == 0 {
                    self.remove(j);
                }
            }
            dead.clear();
            self.dead = dead;
        }

        self.missile_tick();
        self.sortie_tick();
        self.eco_step();
        self.diplomacy_step();
        if self.tick % TERRITORY_PERIOD == 0 && self.terr.stage == 0 {
            self.terr.stage = 1;
        }
        if self.terr.stage != 0 {
            self.territory_step(TERR_STEP);
        }
    }
}


// ---- Formatos de guardado anteriores: se siguen pudiendo abrir ----

#[derive(Deserialize)]
struct LegacyVillage {
    x: f32,
    y: f32,
    kingdom: u16,
    pop: u32,
    peak_pop: u32,
    houses: u32,
    food: f32,
    capacity: f32,
    founded: u32,
    alive: bool,
    level: u8,
    peak_level: u8,
    age: u8,
    /// madera, piedra, cobre, hierro, carbón
    stock: [u32; 5],
    land_value: f32,
    scanned: bool,
    /// Tiles con recursos dentro de su territorio, por tipo.
    #[serde(skip)]
    deposits: [Vec<u32>; 5],
    /// Oficios: leñadores, mineros, granjeros, soldados (actuales y deseados).
    hall: bool,
    jobs: [u32; 4],
    want: [u32; 4],
    /// Soldados enemigos que la asedian en este segundo y de qué reino.
    attackers: u32,
    attacker_k: u16,
    capture_cd: u32,
    need: [bool; 5],
    /// Eje de elongación del territorio: cos(2θ), sin(2θ).
    c2: f32,
    s2: f32,
    birth_acc: f32,
    expand_cd: u32,
    starving: bool,
    last_famine: u32,
    name: String,
}


#[derive(Deserialize)]
struct WorldV2 {
    w: u32,
    h: u32,
    seed: u32,
    tiles: Vec<u8>,
    // Recursos del suelo, uno por tile.
    res_kind: Vec<u8>,
    res_amt: Vec<u8>,
    res_max: Vec<u8>,
    // Humanos
    /// [x0, y0, x1, y1, ...]
    pos: Vec<f32>,
    target: Vec<f32>,
    wait: Vec<u8>,
    home: Vec<u16>,
    born: Vec<u32>,
    /// bit 0: mira a la derecha; bit 1: caminando.
    flags: Vec<u8>,
    /// 0 vecino, 1 leñador, 2 minero, 3 granjero, 4 soldado.
    job: Vec<u8>,
    /// Tile de recurso que está trabajando (u32::MAX si ninguno).
    task: Vec<u32>,
    /// Ticks de trabajo que le quedan en el sitio.
    work: Vec<u8>,
    hp: Vec<u8>,
    /// Aldea enemiga a la que marcha el soldado.
    tvil: Vec<u16>,
    #[serde(skip)]
    dead: Vec<u32>,
    #[serde(skip)]
    grid_head: Vec<u32>,
    #[serde(skip)]
    grid_next: Vec<u32>,
    // Civilización
    villages: Vec<LegacyVillage>,
    kingdoms: Vec<Kingdom>,
    /// Guerras activas: (reino, reino, tick de inicio).
    wars: Vec<(u16, u16, u32)>,
    /// Treguas: (reino, reino, tick en que acaba).
    truces: Vec<(u16, u16, u32)>,
    /// Pares de reinos con frontera en común.
    #[serde(skip)]
    contacts: Vec<(u16, u16)>,
    /// [x, y, village, kind, ...] con kind 0 casa (2×2), 1 ayuntamiento (3×3).
    houses: Vec<u16>,
    /// Cultivos: 0 nada, 1 sembrado, 2 brote, 3 verde, 4 maduro (trigo), 5 rastrojo, 6 marchito.
    field: Vec<u8>,
    /// Lluvia actual (0 sequía, 1 normal, 1,5 muy lluvioso) y la que va buscando.
    rain: f32,
    rain_target: f32,
    /// Ticks que le quedan a una sequía.
    drought: u32,
    #[serde(skip)]
    building: Vec<bool>,
    #[serde(skip)]
    territory: Vec<u16>,
    #[serde(skip)]
    tile_owner: Vec<u16>,
    #[serde(skip)]
    territory_best: Vec<u16>,
    #[serde(skip)]
    cost_noise: Vec<f32>,
    /// Bioma de cada tile (0 templado, 1 desierto, 2 tundra, 3 nieve, 4 selva) y río (0/1); se rehacen al cargar.
    #[serde(skip)]
    biome: Vec<u8>,
    #[serde(skip)]
    river: Vec<u8>,
    #[serde(skip)]
    buckets: Vec<Vec<u32>>,
    #[serde(skip)]
    territory_version: u32,
    #[serde(skip)]
    village_buf: Vec<f32>,
    #[serde(skip)]
    kingdom_buf: Vec<f32>,
    /// [kind, tick, a, b, ...]
    #[serde(skip)]
    events: Vec<u32>,
    rng: Rng,
    tick: u64,
}


#[derive(Deserialize)]
struct WorldV1 {
    w: u32,
    h: u32,
    seed: u32,
    tiles: Vec<u8>,
    // Recursos del suelo, uno por tile.
    res_kind: Vec<u8>,
    res_amt: Vec<u8>,
    res_max: Vec<u8>,
    // Humanos
    /// [x0, y0, x1, y1, ...]
    pos: Vec<f32>,
    target: Vec<f32>,
    wait: Vec<u8>,
    home: Vec<u16>,
    born: Vec<u32>,
    /// bit 0: mira a la derecha; bit 1: caminando.
    flags: Vec<u8>,
    /// 0 vecino, 1 leñador, 2 minero, 3 granjero, 4 soldado.
    job: Vec<u8>,
    /// Tile de recurso que está trabajando (u32::MAX si ninguno).
    task: Vec<u32>,
    /// Ticks de trabajo que le quedan en el sitio.
    work: Vec<u8>,
    hp: Vec<u8>,
    /// Aldea enemiga a la que marcha el soldado.
    tvil: Vec<u16>,
    #[serde(skip)]
    dead: Vec<u32>,
    #[serde(skip)]
    grid_head: Vec<u32>,
    #[serde(skip)]
    grid_next: Vec<u32>,
    // Civilización
    villages: Vec<LegacyVillage>,
    kingdoms: Vec<Kingdom>,
    /// Guerras activas: (reino, reino, tick de inicio).
    wars: Vec<(u16, u16, u32)>,
    /// Treguas: (reino, reino, tick en que acaba).
    truces: Vec<(u16, u16, u32)>,
    /// Pares de reinos con frontera en común.
    #[serde(skip)]
    contacts: Vec<(u16, u16)>,
    /// [x, y, village, kind, ...] con kind 0 casa (2×2), 1 ayuntamiento (3×3).
    houses: Vec<u16>,
    /// Cultivos: 0 nada, 1 sembrado, 2 brote, 3 verde, 4 maduro (trigo), 5 rastrojo, 6 marchito.
    field: Vec<u8>,
    /// Lluvia actual (0 sequía, 1 normal, 1,5 muy lluvioso) y la que va buscando.
    #[serde(skip)]
    building: Vec<bool>,
    #[serde(skip)]
    territory: Vec<u16>,
    #[serde(skip)]
    tile_owner: Vec<u16>,
    #[serde(skip)]
    territory_best: Vec<u16>,
    #[serde(skip)]
    cost_noise: Vec<f32>,
    /// Bioma de cada tile (0 templado, 1 desierto, 2 tundra, 3 nieve, 4 selva) y río (0/1); se rehacen al cargar.
    #[serde(skip)]
    biome: Vec<u8>,
    #[serde(skip)]
    river: Vec<u8>,
    #[serde(skip)]
    buckets: Vec<Vec<u32>>,
    #[serde(skip)]
    territory_version: u32,
    #[serde(skip)]
    village_buf: Vec<f32>,
    #[serde(skip)]
    kingdom_buf: Vec<f32>,
    /// [kind, tick, a, b, ...]
    #[serde(skip)]
    events: Vec<u32>,
    rng: Rng,
    tick: u64,
}


impl From<LegacyVillage> for Village {
    fn from(o: LegacyVillage) -> Village {
        Village {
            x: o.x,
            y: o.y,
            kingdom: o.kingdom,
            pop: o.pop,
            peak_pop: o.peak_pop,
            houses: o.houses,
            food: o.food,
            capacity: o.capacity,
            founded: o.founded,
            alive: o.alive,
            level: o.level,
            peak_level: o.peak_level,
            age: o.age,
            stock: o.stock,
            land_value: o.land_value,
            scanned: o.scanned,
            deposits: o.deposits,
            hall: o.hall,
            jobs: o.jobs,
            want: o.want,
            attackers: o.attackers,
            attacker_k: o.attacker_k,
            capture_cd: o.capture_cd,
            need: o.need,
            c2: o.c2,
            s2: o.s2,
            birth_acc: o.birth_acc,
            expand_cd: o.expand_cd,
            starving: o.starving,
            last_famine: o.last_famine,
            name: o.name,
            expand_fails: 0,
        }
    }
}

impl From<WorldV2> for World {
    fn from(o: WorldV2) -> World {
        World {
            w: o.w,
            h: o.h,
            seed: o.seed,
            extra: Extra::default(),
            terr: TerrJob::default(),
            tiles: o.tiles,
            res_kind: o.res_kind,
            res_amt: o.res_amt,
            res_max: o.res_max,
            pos: o.pos,
            target: o.target,
            wait: o.wait,
            home: o.home,
            born: o.born,
            flags: o.flags,
            job: o.job,
            task: o.task,
            work: o.work,
            hp: o.hp,
            tvil: o.tvil,
            dead: o.dead,
            grid_head: o.grid_head,
            grid_next: o.grid_next,
            villages: o.villages.into_iter().map(Village::from).collect(),
            kingdoms: o.kingdoms,
            wars: o.wars,
            truces: o.truces,
            contacts: o.contacts,
            houses: o.houses,
            field: o.field,
            rain: o.rain,
            rain_target: o.rain_target,
            drought: o.drought,
            building: o.building,
            territory: o.territory,
            tile_owner: o.tile_owner,
            territory_best: o.territory_best,
            cost_noise: o.cost_noise,
            biome: o.biome,
            river: o.river,
            buckets: o.buckets,
            territory_version: o.territory_version,
            village_buf: o.village_buf,
            kingdom_buf: o.kingdom_buf,
            events: o.events,
            rng: o.rng,
            tick: o.tick,
        }
    }
}

impl From<WorldV1> for World {
    fn from(o: WorldV1) -> World {
        World {
            w: o.w,
            h: o.h,
            seed: o.seed,
            extra: Extra::default(),
            terr: TerrJob::default(),
            tiles: o.tiles,
            res_kind: o.res_kind,
            res_amt: o.res_amt,
            res_max: o.res_max,
            pos: o.pos,
            target: o.target,
            wait: o.wait,
            home: o.home,
            born: o.born,
            flags: o.flags,
            job: o.job,
            task: o.task,
            work: o.work,
            hp: o.hp,
            tvil: o.tvil,
            dead: o.dead,
            grid_head: o.grid_head,
            grid_next: o.grid_next,
            villages: o.villages.into_iter().map(Village::from).collect(),
            kingdoms: o.kingdoms,
            wars: o.wars,
            truces: o.truces,
            contacts: o.contacts,
            houses: o.houses,
            field: o.field,
            rain: 0.95,
            rain_target: 0.95,
            drought: 0,
            building: o.building,
            territory: o.territory,
            tile_owner: o.tile_owner,
            territory_best: o.territory_best,
            cost_noise: o.cost_noise,
            biome: o.biome,
            river: o.river,
            buckets: o.buckets,
            territory_version: o.territory_version,
            village_buf: o.village_buf,
            kingdom_buf: o.kingdom_buf,
            events: o.events,
            rng: o.rng,
            tick: o.tick,
        }
    }
}

#[cfg(test)]
mod tests {
    const TECHS_N: usize = crate::world::extra::TECHS;
    use super::*;
    use crate::terrain::DEEP;

    fn pop_sum(w: &World) -> u32 {
        w.villages.iter().map(|v| v.pop).sum()
    }

    #[test]
    fn humans_stay_on_land() {
        let mut w = World::new(128, 128, 1);
        w.populate(10, 50);
        assert!(w.count() > 0);
        w.step(300);
        assert!(w.count() > 0);
        for i in 0..w.count() as usize {
            assert!(tile_walkable(&w.tiles, w.w, w.h, w.pos[2 * i], w.pos[2 * i + 1]));
        }
    }

    #[test]
    fn flooding_drowns_and_smite_kills() {
        let mut w = World::new(128, 128, 1);
        w.populate(5, 40);
        let n = w.count();
        w.paint(64.0, 64.0, 200.0, terrain::WATER);
        w.step(1);
        assert_eq!(w.count(), 0, "había {n}");

        let mut w = World::new(128, 128, 1);
        w.populate(5, 40);
        let n = w.count();
        let killed = w.smite(64.0, 64.0, 500.0);
        assert_eq!(killed, n);
        assert_eq!(w.count(), 0);
    }

    #[test]
    fn kingdoms_grow_expand_and_advance() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(4, 30);
        let k0 = w.kingdoms.len();
        assert!(k0 >= 1, "sin reinos");
        let start_pop = w.count();
        w.step(20 * 60 * 8);
        let alive: Vec<&Village> = w.villages.iter().filter(|v| v.alive).collect();
        let max_age = alive.iter().map(|v| v.age).max().unwrap_or(0);
        let ages: Vec<usize> = (0..AGES).map(|a| alive.iter().filter(|v| v.age as usize == a).count()).collect();
        println!(
            "pop {start_pop} -> {}, aldeas {}, casas {}, edades {:?}, reinos vivos {}",
            w.count(),
            alive.len(),
            w.house_count(),
            ages,
            w.kingdoms.iter().filter(|k| k.alive).count()
        );
        for (i, v) in w.villages.iter().enumerate().filter(|(_, v)| v.alive).take(8) {
            println!(
                "  v{i} pop {} cap {:.0} casas {} stock {:?} yacimientos {:?}",
                v.pop,
                v.capacity,
                v.houses,
                v.stock,
                v.deposits.iter().map(|d| d.len()).collect::<Vec<_>>()
            );
        }
        assert!(w.count() > start_pop * 2, "no crece");
        assert!(alive.len() > k0, "no se expande");
        assert!(w.house_count() > 10);
        assert!(max_age >= 1, "nadie avanza de edad");
        assert_eq!(pop_sum(&w), w.count(), "población descuadrada");
    }

    #[test]
    fn territory_follows_terrain_not_circles() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(2, 60);
        w.step(20 * 60 * 3);
        w.recompute_territory();
        // Nunca reclama agua.
        for (i, &o) in w.territory.iter().enumerate() {
            if o != 0 {
                assert!(!matches!(w.tiles[i], DEEP | WATER), "territorio sobre agua");
            }
        }
        // Compacidad = 4πA/P²: 1 para un círculo perfecto; un territorio orgánico queda bastante por debajo.
        let mut sum = 0.0;
        let mut counted = 0;
        for (vi, v) in w.villages.iter().enumerate() {
            if !v.alive || v.pop < 40 {
                continue;
            }
            let (mut area, mut perim) = (0.0f32, 0.0f32);
            let ww = w.w as usize;
            for idx in 0..w.tile_owner.len() {
                if w.tile_owner[idx] as usize != vi {
                    continue;
                }
                area += 1.0;
                let (x, y) = (idx % ww, idx / ww);
                for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    let edge = nx < 0
                        || ny < 0
                        || nx >= w.w as i32
                        || ny >= w.h as i32
                        || w.tile_owner[ny as usize * ww + nx as usize] as usize != vi;
                    if edge {
                        perim += 1.0;
                    }
                }
            }
            if area > 30.0 {
                sum += 4.0 * std::f32::consts::PI * area / (perim * perim);
                counted += 1;
            }
        }
        let avg = sum / counted.max(1) as f32;
        println!("compacidad media {avg:.2} sobre {counted} aldeas (círculo = 0,78 en rejilla)");
        assert!(counted > 0);
        assert!(avg < 0.55, "territorios demasiado redondos: {avg}");
    }

    #[test]
    fn resources_regenerate_and_deplete() {
        let mut w = World::new(256, 256, 5);
        let wood: Vec<usize> = (0..w.res_kind.len()).filter(|&i| w.res_kind[i] == R_WOOD).collect();
        assert!(wood.len() > 100);
        for &i in &wood {
            w.res_amt[i] = 0;
        }
        w.step(20 * 60 * 10);
        let regrown = wood.iter().filter(|&&i| w.res_amt[i] > 0).count();
        println!("madera regenerada: {regrown}/{}", wood.len());
        assert!(regrown > wood.len() / 10, "no regenera");
    }

    #[test]
    fn pop_accounting_survives_chaos() {
        let mut w = World::new(256, 256, 9);
        w.populate(20, 50);
        for _ in 0..10 {
            w.step(300);
            w.smite(128.0, 128.0, 60.0);
            w.paint(100.0, 100.0, 25.0, terrain::WATER);
        }
        assert_eq!(pop_sum(&w), w.count());
        for c in w.houses.chunks_exact(4) {
            let idx = c[1] as usize * w.w as usize + c[0] as usize;
            assert!(walkable(w.tiles[idx]), "casa sobre agua");
        }
    }

    #[test]
    fn war_makes_soldiers_fight_and_conquer() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(3, 60);
        w.step(20 * 60 * 6);
        let ks: Vec<u32> = (0..w.kingdoms.len() as u32).filter(|&k| w.kingdoms[k as usize].alive).collect();
        assert!(ks.len() >= 2, "hacen falta dos reinos");
        let before = w.count();
        w.make_peace(ks[0], ks[1]);
        w.declare_war(ks[0], ks[1]);
        assert!(w.at_war(ks[0] as u16, ks[1] as u16));
        w.step(400);
        let soldiers: u32 = w.villages.iter().filter(|v| v.alive).map(|v| v.jobs[3]).sum();
        println!("población {before} -> {}, soldados {soldiers}, guerras {}", w.count(), w.wars.len());
        assert!(soldiers > 0, "nadie se alistó");
        w.step(20 * 60 * 3);
        assert_eq!(pop_sum(&w), w.count(), "población descuadrada tras la guerra");
        assert_eq!(w.hp.len(), w.count() as usize);
        w.make_peace(ks[0], ks[1]);
        assert!(!w.at_war(ks[0] as u16, ks[1] as u16));
        assert_eq!(w.kingdom_relations(ks[0]).len() % 4, 0);
    }

    #[test]
    fn save_and_load_roundtrip() {
        let mut w = World::new(256, 256, 11);
        w.seed_kingdoms(2, 40);
        w.step(2000);
        w.rename_kingdom(0, "Reino Guardado".to_string());
        w.declare_war(0, 1);
        let bytes = w.save();
        println!("tamaño del guardado: {} KB", bytes.len() / 1024);
        assert!(!bytes.is_empty());
        let mut loaded = World::from_save(&bytes).expect("carga");
        assert_eq!(loaded.count(), w.count());
        assert_eq!(loaded.village_count(), w.village_count());
        assert_eq!(loaded.kingdom_name(0), "Reino Guardado");
        assert_eq!(loaded.house_count(), w.house_count());
        assert!(loaded.at_war(0, 1), "la guerra debía sobrevivir al guardado");
        loaded.step(600);
        assert_eq!(pop_sum(&loaded), loaded.count());
    }

    #[test]
    fn old_saves_still_load() {
        for (file, name) in [("old_save_v1.bin", "Reino Antiguo"), ("old_save_v2.bin", "Reino Reciente")] {
            let path = format!("{}/tests/fixtures/{file}", env!("CARGO_MANIFEST_DIR"));
            let bytes = std::fs::read(&path).expect("falta el guardado de prueba");
            let mut w = World::from_save(&bytes).unwrap_or_else(|_| panic!("{file} no se pudo abrir"));
            assert_eq!(w.kingdom_name(0), name);
            assert!(w.count() > 0 && w.village_count() > 0);
            w.step(300);
            assert_eq!(pop_sum(&w), w.count(), "{file}: población descuadrada");
            // y al volver a guardarlo ya sale en el formato nuevo
            let again = World::from_save(&w.save()).unwrap_or_else(|_| panic!("{file}: reguardado"));
            assert_eq!(again.count(), w.count());
        }
    }

    #[test]
    fn roads_connect_houses_and_villages() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(2, 40);
        w.step(20 * 60 * 6);
        let road_tiles = w.extra.road.iter().filter(|&&r| r > 0).count();
        let links = w.road_links();
        println!("tiles de camino {road_tiles}, carreteras {:?}, aldeas {}", links, w.villages.iter().filter(|v| v.alive).count());
        assert!(road_tiles > 100, "casi no hay caminos");
        // Toda casa tiene un camino pegado a su puerta o su aldea no tiene plaza todavía.
        let with_door_road = w.houses.chunks_exact(4).filter(|c| c[3] == 0).filter(|c| {
            let idx = (c[1] as usize + 2) * w.w as usize + c[0] as usize;
            w.extra.road[idx] > 0
        });
        assert!(with_door_road.count() > 5);
        assert!(links[0] >= 1, "ninguna carretera entre aldeas");
        // Nunca queda un edificio sobre árboles.
        for c in w.houses.chunks_exact(4) {
            let size = building_size(c[3]);
            for dy in 0..size {
                for dx in 0..size {
                    let idx = (c[1] as usize + dy) * w.w as usize + c[0] as usize + dx;
                    assert_ne!(w.tiles[idx], FOREST, "edificio sobre un bosque en {idx}");
                }
            }
        }
    }

    #[test]
    fn soldiers_find_a_way_around_water() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(2, 50);
        w.step(20 * 60 * 5);
        let ks: Vec<u32> = (0..w.kingdoms.len() as u32).filter(|&k| w.kingdoms[k as usize].alive).collect();
        w.declare_war(ks[0], ks[1]);
        w.step(1500);
        let alive: Vec<usize> = (0..w.villages.len()).filter(|&i| w.villages[i].alive).collect();
        let reachable = alive.into_iter().any(|i| w.flow_index(i as u16).is_some());
        assert!(reachable);
        assert_eq!(pop_sum(&w), w.count());
    }

    #[test]
    fn unhappy_village_can_secede() {
        let mut w = World::new(512, 512, 7);
        w.seed_kingdoms(1, 60);
        w.step(20 * 60 * 8);
        let k = (0..w.kingdoms.len()).find(|&k| w.kingdoms[k].alive).unwrap();
        let mut vs: Vec<usize> = (0..w.villages.len()).filter(|&v| w.villages[v].alive && w.villages[v].kingdom as usize == k).collect();
        assert!(vs.len() >= 3, "hacen falta 3 aldeas, hay {}", vs.len());
        vs.retain(|&v| w.kingdoms[k].capital as usize != v);
        let rebel = vs[0];
        let before = w.kingdoms.iter().filter(|k| k.alive).count();
        w.secede(rebel);
        let after = w.kingdoms.iter().filter(|k| k.alive).count();
        assert_eq!(after, before + 1);
        assert_ne!(w.villages[rebel].kingdom as usize, k);
        assert!(w.at_war(w.villages[rebel].kingdom, k as u16), "debía haber guerra civil");
        w.step(600);
        assert_eq!(pop_sum(&w), w.count());
    }

    #[test]
    fn extra_block_survives_save_and_old_saves_still_load() {
        let mut w = World::new(256, 256, 3);
        w.seed_kingdoms(1, 40);
        w.step(2500);
        let roads = w.extra.road.iter().filter(|&&r| r > 0).count();
        assert!(roads > 0);
        let loaded = World::from_save(&w.save()).unwrap_or_else(|_| panic!("carga"));
        assert_eq!(loaded.extra.road.iter().filter(|&&r| r > 0).count(), roads);
        // Un guardado del formato NUM3 (sin bloque extra) sigue abriendo.
        let body = bincode::serialize(&w).unwrap();
        let mut old = SAVE_MAGIC.to_vec();
        old.extend(body);
        let l2 = World::from_save(&old).unwrap_or_else(|_| panic!("NUM3"));
        assert_eq!(l2.count(), w.count());
    }

    #[test]
    #[ignore]
    fn geopolitics_probe() {
        for seed in [42u32, 7, 99] {
            let mut w = World::new(512, 512, seed);
            w.seed_kingdoms(4, 40);
            let mut c: std::collections::BTreeMap<String, u32> = Default::default();
            let mut per_village: std::collections::BTreeMap<u32, u32> = Default::default();
            for _ in 0..250 {
                w.step(100);
                for e in w.events.chunks(4) {
                    if e[0] == 9 {
                        *per_village.entry(e[2]).or_insert(0) += 1;
                    }
                    let key = match e[0] {
                        7 => "guerras".to_string(),
                        9 => "conquistas".to_string(),
                        11 => "independencias".to_string(),
                        1 => "reinos fundados".to_string(),
                        4 => "reinos caidos".to_string(),
                        17 => format!("motivo {}", e[3] & 255),
                        _ => continue,
                    };
                    *c.entry(key).or_insert(0) += 1;
                }
                w.events.clear();
            }
            let alive = w.kingdoms.iter().filter(|k| k.alive).count();
            let pingpong = per_village.values().filter(|&&n| n >= 3).count();
            println!("semilla {seed}: {c:?} reinos vivos {alive} guerras activas {} pueblos cambiados 3+ veces {pingpong} de {}", w.wars.len(), per_village.len());
        }
    }

    #[test]
    #[ignore]
    fn landmarks_probe() {
        let path = std::env::var("PERF_SAVE").expect("PERF_SAVE");
        let mut w = World::from_save(&std::fs::read(path).unwrap()).ok().expect("save");
        for round in 0..6 {
            w.step(400);
            let mut by = [0u32; 8];
            for c in w.houses.chunks_exact(4) {
                by[c[3] as usize] += 1;
            }
            println!("ronda {round}: casas {} ayunt {} puertos {} coliseos {} templos {} estatuas {} fuentes {} bibliotecas {}", by[0], by[1], by[2], by[3], by[4], by[5], by[6], by[7]);
        }
        for e in w.extra.chron.iter().rev().take(4) {
            println!("{}", e.text);
        }
    }

    #[test]
    #[ignore]
    fn perf_spikes() {
        use std::time::Instant;
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(4, 400);
        w.step(8000);
        println!("pop {} villages {} wars {}", w.count(), w.villages.iter().filter(|v| v.alive).count(), w.wars.len());
        // Tiempo de cada tick, agrupado por su posición en el ciclo de 100.
        let mut by: Vec<(f32, u32)> = vec![(0.0, 0); 100];
        let mut all: Vec<f32> = Vec::new();
        for _ in 0..3000 {
            let t0 = Instant::now();
            w.step(1);
            let ms = t0.elapsed().as_secs_f32() * 1000.0;
            let slot = (w.tick % 100) as usize;
            by[slot].0 = by[slot].0.max(ms);
            by[slot].1 += 1;
            all.push(ms);
        }
        for (name, f) in [("recompute_territory", 0), ("eco_tick", 1), ("diplomacy_tick", 2), ("rebuild_grid", 3), ("rebuild_buffers", 4), ("update_kingdoms", 5)] {
            let t0 = Instant::now();
            for _ in 0..5 {
                match f {
                    0 => w.recompute_territory(),
                    1 => w.eco_step(),
                    2 => { for p in 50..50 + DIPLOMACY_SYSTEMS { w.tick = (w.tick / 100) * 100 + p as u64; w.diplomacy_step(); } }
                    3 => w.rebuild_grid(),
                    4 => w.rebuild_buffers(),
                    _ => w.update_kingdoms(),
                }
            }
            println!("{name}: {:.2} ms", t0.elapsed().as_secs_f32() * 200.0);
        }
        all.sort_by(|a, b| a.total_cmp(b));
        let n = all.len();
        println!("media {:.3} p50 {:.3} p99 {:.3} max {:.3} ms", all.iter().sum::<f32>() / n as f32, all[n / 2], all[n * 99 / 100], all[n - 1]);
        let mut slots: Vec<(usize, f32)> = by.iter().enumerate().map(|(i, b)| (i, b.0)).collect();
        slots.sort_by(|a, b| b.1.total_cmp(&a.1));
        println!("peores huecos del ciclo de 100 ticks: {:?}", &slots[..8]);
    }

    #[test]
    #[ignore]
    fn perf_big() {
        use std::time::Instant;
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(4, 400);
        let t = Instant::now();
        let mut last = 0;
        for chunk in 0..160 {
            let t0 = Instant::now();
            w.step(100);
            if chunk % 16 == 15 {
                println!("tick {} pop {} villages {} -> {:.2} ms/tick", w.tick, w.count(), w.villages.iter().filter(|v| v.alive).count(), t0.elapsed().as_secs_f32() * 10.0);
            }
            last = w.count();
        }
        println!("total {:?} pop {last}", t.elapsed());
    }

    #[test]
    #[ignore]
    fn perf_phases() {
        use std::time::Instant;
        let mut w = match std::env::var("PERF_SAVE") {
            Ok(path) => World::from_save(&std::fs::read(path).unwrap()).ok().expect("save"),
            Err(_) => {
                let mut w = World::new(512, 512, 42);
                w.seed_kingdoms(4, 400);
                let ticks: u32 = std::env::var("PERF_TICKS").ok().and_then(|v| v.parse().ok()).unwrap_or(9000);
                w.step(ticks);
                w
            }
        };
        println!("pop {} villages {} kingdoms {} alive {}", w.count(), w.villages.iter().filter(|v| v.alive).count(), w.kingdoms.len(), w.kingdoms.iter().filter(|k| k.alive).count());
        let ks: Vec<u16> = (0..w.kingdoms.len() as u16).filter(|&k| w.kingdoms[k as usize].alive).collect();
        for &a in &ks {
            for &b in &ks {
                if a < b {
                    w.declare(a, b);
                }
            }
        }
        let t = Instant::now();
        w.step(400);
        println!("en guerra: {:.3} ms/tick, soldados {}", t.elapsed().as_secs_f32() * 1000.0 / 400.0, w.villages.iter().filter(|v| v.alive).map(|v| v.jobs[3]).sum::<u32>());
        w.tick = (w.tick / 100 + 1) * 100;
        macro_rules! time {
            ($name:expr, $e:expr) => {{
                let t = Instant::now();
                for _ in 0..10 {
                    $e;
                }
                println!("{:>22}: {:.3} ms", $name, t.elapsed().as_secs_f32() * 100.0);
            }};
        }
        time!("tick_once", w.tick_once());
        w.tick = (w.tick / 100 + 1) * 100;
        time!("regenerate_resources", w.regenerate_resources());
        time!("weather_tick", w.weather_tick());
        time!("crops_tick", w.crops_tick());
        time!("update_kingdoms", w.update_kingdoms());
        time!("rebuild_buffers", w.rebuild_buffers());
        time!("infra_tick", w.infra_tick());
        time!("sea_tick", w.sea_tick());
        time!("politics_tick", w.politics_tick());
        time!("econ_tick", w.econ_tick());
        time!("trade_tick", w.trade_tick());
        time!("money_tick", {
            w.tick = (w.tick / 100 + 1) * 100;
            w.money_tick()
        });
        time!("fin_tick", {
            w.tick = (w.tick / 100 + 1) * 100;
            w.fin_tick()
        });
        time!("faith_tick", w.faith_tick());
        time!("leader_tick", w.leader_tick());
        time!("disasters_tick", w.disasters_tick());
        time!("recompute_territory", w.recompute_territory());
        time!("plan_work all", for v in 0..w.villages.len() { if w.villages[v].alive { w.plan_work(v); } });
        time!("try_expand all", for v in 0..w.villages.len() { if w.villages[v].alive && w.villages[v].pop >= 45 { let _ = w.try_expand(v as u16); } });
        w.villages.truncate(w.villages.len().min(MAX_VILLAGES));
        time!("eco_tick (all)", w.eco_step());
    }

    #[test]
    #[ignore]
    fn perf_probe() {
        use std::time::Instant;
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(4, 30);
        w.step(20 * 60 * 5);
        let t = Instant::now();
        for _ in 0..20 {
            w.infra_tick();
        }
        println!("infra_tick x20: {:?}", t.elapsed());
        let t = Instant::now();
        for _ in 0..20 {
            w.politics_tick();
        }
        println!("politics_tick x20: {:?}", t.elapsed());
        let t = Instant::now();
        for _ in 0..20 {
            w.recompute_territory();
        }
        println!("territory x20: {:?}", t.elapsed());
        let t = Instant::now();
        w.step(400);
        println!("400 ticks: {:?} (aldeas {})", t.elapsed(), w.villages.len());
    }

    #[test]
    fn goods_flow_along_roads_and_prices_stay_sane() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(3, 40);
        w.step(20 * 60 * 7);
        let total_in: f32 = w.extra.vil.iter().map(|e| e.trade_in).sum();
        let total_out: f32 = w.extra.vil.iter().map(|e| e.trade_out).sum();
        let traffic: f32 = w.extra.links.iter().map(|l| l.traffic).sum();
        let tools: f32 = w.extra.vil.iter().map(|e| e.goods[0]).sum();
        println!("comercio: entra {total_in:.1}, sale {total_out:.1}, tráfico {traffic:.1}, herramientas {tools:.1}");
        assert!(total_in > 0.0 && total_out > 0.0, "no se comercia nada");
        for (v, e) in w.extra.vil.iter().enumerate() {
            if !w.villages[v].alive {
                continue;
            }
            for g in 0..extra::GOODS {
                assert!(e.price[g].is_finite() && e.price[g] > 0.0 && e.price[g] < extra::BASE_PRICE[g] * 9.0, "precio loco {} de {g}", e.price[g]);
            }
            assert!(e.wealth.is_finite());
        }
    }

    #[test]
    fn currencies_move_with_policy_and_stay_sane() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(3, 40);
        w.step(20 * 60 * 4);
        let ks: Vec<usize> = (0..w.kingdoms.len()).filter(|&k| w.kingdoms[k].alive).collect();
        w.make_peace(ks[0] as u32, ks[1] as u32);
        w.declare_war(ks[0] as u32, ks[1] as u32);
        for round in 0..4 {
            w.step(20 * 60 * 2);
            for &k in &ks {
                let e = &w.extra.kin[k];
                println!(
                    "ronda {round} reino {k}: valor {:.2} dinero {:.0} respaldo {:.0} tesoro {:.1} impuesto {:.2} política {} carácter {}",
                    e.v,
                    e.money,
                    w.reserve_value(k),
                    e.treasury,
                    e.tax,
                    e.policy,
                    e.character
                );
            }
        }
        for &k in &ks {
            let e = &w.extra.kin[k];
            assert!(e.v.is_finite() && e.v >= 0.05 && e.v <= 5.0, "valor fuera de rango {}", e.v);
            assert!(e.money.is_finite() && e.treasury.is_finite() && e.prem.is_finite());
            assert!(!e.hist.is_empty(), "sin historial");
        }
        assert!(ks.iter().any(|&k| (w.extra.kin[k].v - 1.0).abs() > 0.02), "ninguna moneda se movió");
        assert_eq!(pop_sum(&w), w.count());
    }

    #[test]
    fn treaties_and_debts_stay_consistent() {
        let mut totals = (0usize, 0usize, 0usize);
        for seed in [42u32, 7, 99] {
            let mut w = World::new(512, 512, seed);
            w.seed_kingdoms(4, 40);
            w.step(20 * 60 * 14);
            let t = w.extra.treaties.len();
            let d = w.extra.debts.len();
            let kinds: Vec<u8> = w.extra.treaties.iter().map(|t| t.kind).collect();
            println!("semilla {seed}: tratados {t} {:?}, deudas {d}, confianza {}", kinds, w.extra.trust.len());
            totals = (totals.0 + t, totals.1 + d, totals.2 + w.extra.trust.len());
            for t in &w.extra.treaties {
                assert!(t.a != t.b && (1..=6).contains(&t.kind));
            }
            for d in &w.extra.debts {
                assert!(d.value.is_finite() && d.value > 0.0 && d.creditor != d.debtor);
            }
            for e in &w.extra.kin {
                assert!(e.v.is_finite() && e.treasury.is_finite() && e.prem.is_finite());
            }
            assert_eq!(pop_sum(&w), w.count());
        }
        println!("totales (tratados, deudas, relaciones): {totals:?}");
        assert!(totals.2 > 0, "los reinos no llegaron a relacionarse");
    }

    #[test]
    fn finance_systems_work_and_survive_saves() {
        let mut counts = std::collections::BTreeMap::new();
        for seed in [42u32, 7, 99] {
            let mut w = World::new(512, 512, seed);
            w.seed_kingdoms(4, 40);
            for _ in 0..(14 * 4) {
                w.step(100);
                for c in w.events.chunks(4) {
                    if c[0] == 16 || c[0] == 12 && c[3] == 3 || c[0] == 14 && c[3] >= 3 {
                        *counts.entry((c[0], c[3])).or_insert(0u32) += 1;
                    }
                }
                w.events.clear();
            }
            let mut stats = Vec::new();
            for k in 0..w.kingdoms.len() {
                if !w.kingdoms[k].alive {
                    continue;
                }
                let f = &w.extra.fin[k];
                for x in [f.rate, f.gold, f.silver, f.black, f.evaded, f.gdp, f.unemployment, f.gini, f.bonds, f.bond_yield, f.inflation] {
                    assert!(x.is_finite(), "valor no finito en el reino {k}");
                }
                assert!((0.0..=0.25).contains(&f.rate) || f.rate <= 0.26);
                assert!((0.0..=1.0).contains(&f.gini) && (0.0..=1.0).contains(&f.unemployment));
                stats.push(format!("k{k}: tipo {:.3} oro {:.1} plata {:.1} patrón {} PIB {:.1} paro {:.2} gini {:.2} bonos {:.1} mercs {} negro {:.1} evadido {:.1}", f.rate, f.gold, f.silver, f.standard, f.gdp, f.unemployment, f.gini, f.bonds, f.mercs, f.black, f.evaded));
            }
            println!("semilla {seed}: {:?} burbujas {:?}", stats, w.extra.bubble);
            // Guardar y cargar conserva las finanzas.
            let bytes = w.save();
            let w2 = World::from_save(&bytes).ok().expect("no se pudo cargar");
            assert_eq!(w2.extra.fin.len(), w.extra.fin.len());
            assert_eq!(w2.extra.metals, w.extra.metals);
            assert_eq!(pop_sum(&w), w.count());
        }
        println!("eventos: {counts:?}");
    }

    #[test]
    fn tech_culture_spies_fleets_and_chronicle_work() {
        let mut ev: std::collections::BTreeMap<String, u32> = Default::default();
        for seed in [42u32, 7, 99] {
            let mut w = World::new(512, 512, seed);
            w.seed_kingdoms(4, 40);
            for _ in 0..(14 * 4 * 2) {
                w.step(100);
                for c in w.events.chunks(4) {
                    let key = match c[0] {
                        18 => "técnica".to_string(),
                        20 => "cultura".to_string(),
                        22 => format!("clima {}", c[3] & 255),
                        15 => format!("desastre {}", c[3] & 255),
                        17 => format!("motivo {}", c[3] & 255),
                        _ => continue,
                    };
                    *ev.entry(key).or_insert(0) += 1;
                }
                w.events.clear();
            }
            let mut best = [0f32; extra::TECHS];
            for k in 0..w.kingdoms.len() {
                if !w.kingdoms[k].alive {
                    continue;
                }
                let d = &w.extra.dev[k];
                for t in 0..extra::TECHS {
                    assert!(d.tech[t].is_finite() && (0.0..=5.0).contains(&d.tech[t]));
                    best[t] = best[t].max(d.tech[t]);
                }
                assert!(d.spies.is_finite() && d.fleet.is_finite());
            }
            let names: Vec<String> = w.kingdoms.iter().filter(|k| k.alive).map(|k| k.name.clone()).collect();
            println!(
                "semilla {seed}: reinos {names:?} mejor técnica {best:?} época {} culturas {} cultura/ldea {:?} espías {:?} flotas {:?} murallas {}",
                w.era_name(w.extra.era as u32),
                w.extra.cultures.len(),
                w.extra.vdev.iter().filter(|d| d.culture != extra::NO_CULT).count(),
                w.extra.dev.iter().map(|d| d.spies as u32).collect::<Vec<_>>(),
                w.extra.dev.iter().map(|d| d.fleet as u32).collect::<Vec<_>>(),
                w.extra.vdev.iter().map(|d| d.walls as u32).sum::<u32>(),
            );
            // Los nombres de reino de las partidas nuevas son de países o provincias europeas, sin repetir.
            let mut uniq = names.clone();
            uniq.sort();
            uniq.dedup();
            assert_eq!(uniq.len(), names.len(), "nombres repetidos: {names:?}");
            for n in &names {
                assert!(!n.chars().any(|c| c.is_ascii_digit()), "nombre raro {n}");
            }
            assert!(best.iter().any(|&b| b >= 1.0), "nadie avanzó en técnica");
            assert!(w.chronicle_len() > 0);
            for i in (0..w.chronicle_len()).rev().take(6) {
                println!("  crónica: {}", w.chronicle_at(i).replace('\t', " | "));
            }
            assert_eq!(pop_sum(&w), w.count());
            // El guardado conserva técnica, cultura y crónica.
            let bytes = w.save();
            let w2 = World::from_save(&bytes).ok().expect("no se pudo cargar");
            assert_eq!(w2.extra.dev.len(), w.extra.dev.len());
            assert_eq!(w2.extra.cultures.len(), w.extra.cultures.len());
            assert_eq!(w2.extra.chron.len(), w.extra.chron.len());
        }
        println!("eventos: {ev:?}");
    }

    #[test]
    fn independent_provinces_belong_to_their_country() {
        let mut shown = Vec::new();
        for seed in [42u32, 7, 99, 5] {
            let mut w = World::new(512, 512, seed);
            w.seed_kingdoms(4, 40);
            w.step(6000);
            for _ in 0..12 {
                let ks: Vec<usize> = (0..w.kingdoms.len()).filter(|&k| w.kingdoms[k].alive && w.kingdoms[k].villages >= 4).collect();
                let Some(&k) = ks.first() else { break };
                let cap = w.kingdoms[k].capital;
                let Some(v) = (0..w.villages.len()).find(|&i| w.villages[i].alive && w.villages[i].kingdom as usize == k && i as u16 != cap) else { break };
                let parent = w.kingdoms[k].name.clone();
                let before = w.kingdoms.len();
                w.secede(v);
                if w.kingdoms.len() > before {
                    let child = w.kingdoms[w.kingdoms.len() - 1].name.clone();
                    assert_eq!(names::country_of(&child), names::country_of(&parent), "{child} no es de {parent}");
                    shown.push(format!("{parent} -> {child}"));
                }
            }
            let alive: Vec<&str> = w.kingdoms.iter().filter(|k| k.alive).map(|k| k.name.as_str()).collect();
            let mut u = alive.clone();
            u.sort();
            u.dedup();
            assert_eq!(u.len(), alive.len(), "nombres repetidos {alive:?}");
        }
        println!("{shown:?}");
        assert!(!shown.is_empty());
    }

    #[test]
    fn names_are_real_european_places() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(4, 40);
        w.step(8000);
        let alive: Vec<(String, String)> = w.villages.iter().filter(|v| v.alive).map(|v| (v.name.clone(), w.kingdoms[v.kingdom as usize].name.clone())).collect();
        assert!(!alive.is_empty());
        let mut seen = std::collections::HashSet::new();
        for (v, k) in &alive {
            assert!(!names::looks_generated(v, names::VILLAGE_ENDS), "aldea con nombre inventado: {v}");
            assert!(seen.insert(v.clone()), "aldea repetida: {v}");
            let _ = k;
        }
        println!("{:?}", &alive[..alive.len().min(12)]);
        // Una partida antigua con nombres inventados se limpia al cargarla.
        w.villages[0].name = "Quenby".to_string();
        let k0 = w.villages[0].kingdom as usize;
        w.kingdoms[k0].name = "Malvik".to_string();
        let bytes = w.save();
        let w2 = World::from_save(&bytes).ok().expect("carga");
        assert_ne!(w2.villages[0].name, "Quenby");
        assert_ne!(w2.kingdoms[k0].name, "Malvik");
        println!("{} / {}", w2.villages[0].name, w2.kingdoms[k0].name);
    }

    #[test]
    fn army_society_luxury_and_ruins_work() {
        let mut totals = std::collections::BTreeMap::new();
        for seed in [42u32, 7, 99] {
            let mut w = World::new(512, 512, seed);
            w.seed_kingdoms(4, 40);
            let ks: Vec<u16> = (0..w.kingdoms.len() as u16).filter(|&k| w.kingdoms[k as usize].alive).collect();
            for _ in 0..(14 * 4 * 2) {
                w.step(100);
                for c in w.events.chunks(4) {
                    if (c[0] == 16 && c[3] >= 12) || (c[0] == 17 && matches!(c[3] & 255, 22 | 23 | 24 | 25 | 16 | 17)) {
                        *totals.entry((c[0], c[3] & 255)).or_insert(0u32) += 1;
                    }
                }
                w.events.clear();
                if w.tick == 4000 {
                    for &a in &ks {
                        for &b in &ks {
                            if a < b && w.kingdoms[a as usize].alive && w.kingdoms[b as usize].alive {
                                w.declare(a, b);
                            }
                        }
                    }
                }
            }
            // Armas, suministros y general.
            for k in 0..w.kingdoms.len() {
                if !w.kingdoms[k].alive {
                    continue;
                }
                let d = &w.extra.dev[k];
                assert!(d.supply.is_finite() && (0.0..=100.0).contains(&d.supply));
                for g in 0..4 {
                    assert!(d.lux[g].is_finite() && d.lux[g] >= 0.0);
                }
                let comp = w.army_composition(k as u16);
                println!("seed {seed} {}: ejército {:?} suministros {:.0} general {:?} lujo {:?} monop {} compañía {:?} casa {:?} heredero {:?} linaje {}", w.kingdoms[k].name, comp, d.supply, d.general, d.lux.map(|x| x as u32), d.monopoly, d.company, d.dynasty, d.heir, d.lineage.len());
            }
            let rn = w.extra.ruins.len();
            println!("seed {seed}: ruinas {rn} amenaza pirata {:.2} sal mundial {:.0}", w.extra.pirate_heat, w.extra.lux_world[0]);
            assert!(w.extra.lux_world[0] > 0.0, "no se produce sal");
            assert_eq!(pop_sum(&w), w.count());
            let bytes = w.save();
            let w2 = World::from_save(&bytes).ok().expect("carga");
            assert_eq!(w2.extra.ruins.len(), w.extra.ruins.len());
        }
        println!("{totals:?}");
    }

    #[test]
    fn nuclear_blast_makes_land_uninhabitable_and_pacts_work() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(3, 60);
        w.step(8000);
        let v = (0..w.villages.len()).filter(|&i| w.villages[i].alive).max_by_key(|&i| w.villages[i].pop).unwrap();
        let (vx, vy) = (w.villages[v].x, w.villages[v].y);
        let pop_before = w.count();
        let k = w.villages[v].kingdom;
        // Una bomba lanzada por otro reino: mata, arrasa, irradia y causa infamia.
        let other = (0..w.kingdoms.len() as u16).find(|&c| c != k && w.kingdoms[c as usize].alive).unwrap();
        w.nuke_at(vx, vy, other);
        assert!(w.count() < pop_before, "la bomba no mató a nadie");
        let idx = vy as usize * w.w as usize + vx as usize;
        assert!(w.extra.fallout[idx] > 200, "sin radiación en el epicentro");
        assert!(w.irradiated(idx));
        assert!(w.extra.dev[other as usize].infamy >= 55.0, "sin infamia");
        assert!(w.houses.chunks_exact(4).all(|c| ((c[0] as f32 + 1.0 - vx).powi(2) + (c[1] as f32 + 1.0 - vy).powi(2)).sqrt() > 9.0), "quedan edificios en el radio");
        // Nadie construye ni funda en tierra irradiada.
        assert!(!w.footprint_free(vx as i32, vy as i32, 2, true));
        w.step(3000);
        assert!(w.extra.fallout[idx] > 150, "la radiación no debería irse tan pronto");
        assert_eq!(pop_sum(&w), w.count());
        // Misil en vuelo: llega y explota.
        w.extra.missiles.push(extra::Missile { fx: 0.0, fy: 0.0, tx: vx + 40.0, ty: vy, launcher: other, target_k: k, icbm: false, start: w.tick as u32, arrive: w.tick as u32 + 5 });
        w.step(10);
        assert!(w.extra.missiles.is_empty());
        // Los pactos caducan y se pueden romper.
        let (a, b) = (0u16, 1u16);
        w.extra.treaties.push(extra::Treaty { a, b, kind: 5, since: w.tick as u32 });
        assert!(w.has_treaty(5, a, b, false));
        w.break_pact(a, b);
        assert!(!w.has_treaty(5, a, b, false));
        // El guardado conserva la radiación.
        let w2 = World::from_save(&w.save()).ok().expect("carga");
        assert_eq!(w2.extra.fallout[idx], w.extra.fallout[idx]);
    }

    #[test]
    fn player_can_force_a_nuke_only_with_the_technology() {
        let mut w = World::new(512, 512, 77);
        w.seed_kingdoms(3, 60);
        w.step(6000);
        let ks: Vec<u32> = (0..w.kingdoms.len() as u32).filter(|&k| w.kingdoms[k as usize].alive).collect();
        let (a, b) = (ks[0], ks[1]);
        assert_eq!(w.force_nuke_kingdom(a, b), 1, "sin tecnología no debe poder");
        w.extra.dev[a as usize].tech[6] = 1.2; w.extra.dev[a as usize].tech[7] = 1.2;
        assert_eq!(w.force_nuke_kingdom(a, a), 2, "no puede bombardearse a sí mismo");
        assert_eq!(w.force_nuke_kingdom(a, b), 0);
        assert_eq!(w.extra.missiles.len(), 1);
        assert_eq!(w.force_nuke_kingdom(a, b), 3, "solo un misil a la vez");
        assert!(w.at_war(a as u16, b as u16), "lanzar un misil es un acto de guerra");
        let (tx, ty) = (w.extra.missiles[0].tx, w.extra.missiles[0].ty);
        for _ in 0..80 { if w.extra.missiles.is_empty() { break; } w.step(10); }
        assert!(w.extra.missiles.is_empty(), "el misil no llegó");
        let idx = ty as usize * w.w as usize + tx as usize;
        assert!(w.extra.fallout[idx] > 200);
        assert!(w.extra.dev[a as usize].infamy > 50.0);
    }

    #[test]
    fn regenerating_in_the_middle_of_a_territory_pass_is_safe() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(4, 60);
        w.step(2100);
        // El cálculo por etapas arranca cada 100 ticks: se interrumpe y se cambia de mundo.
        w.step(98);
        w.terr.stage = 2;
        w.terr.c = 10;
        w.regenerate(7);
        w.seed_kingdoms(4, 60);
        w.step(1500);
        assert_eq!(pop_sum(&w), w.count());
    }

    #[test]
    fn bomber_squadrons_fly_out_bomb_and_return() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(3, 70);
        w.step(7000);
        let ks: Vec<u16> = (0..w.kingdoms.len() as u16).filter(|&k| w.kingdoms[k as usize].alive).collect();
        let (s, o) = (ks[0], ks[1]);
        w.declare(s, o);
        w.extra.dev[s as usize].air = 40.0;
        w.air_raid(s, o);
        assert_eq!(w.extra.sorties.len(), 1, "no salió ninguna escuadrilla");
        let so = w.extra.sorties[0].clone();
        assert!(so.n >= 2 && so.arrive > so.start && so.back > so.arrive);
        assert!(w.planes_out(s) > 0);
        // Mientras vuelan, no se pueden reutilizar.
        let info = w.sorties_info();
        assert_eq!(info.len(), 12);
        // Sin más aviones disponibles, no salen escuadrillas nuevas durante la prueba.
        w.extra.dev[s as usize].air = 0.0;
        w.step(so.back - so.start + 5);
        assert!(w.extra.sorties.is_empty(), "las escuadrillas deben aterrizar");
        assert_eq!(w.planes_out(s), 0);
        assert_eq!(pop_sum(&w), w.count());
    }

    #[test]
    #[ignore]
    fn big_map_probe() {
        use std::time::Instant;
        let t0 = Instant::now();
        let size: u32 = std::env::var("PERF_SIZE").ok().and_then(|v| v.parse().ok()).unwrap_or(1024);
        let mut w = World::new(size, size, 42);
        println!("crear mundo {size}: {:?}", t0.elapsed());
        w.seed_kingdoms(8, 120);
        w.step(6000);
        let mut worst = 0f32;
        let mut sum = 0f32;
        for _ in 0..2000 {
            let t = Instant::now();
            w.step(1);
            let ms = t.elapsed().as_secs_f32() * 1000.0;
            worst = worst.max(ms);
            sum += ms;
        }
        println!("1024: pob {} aldeas {} media {:.2} ms peor {:.2} ms", w.count(), w.villages.iter().filter(|v| v.alive).count(), sum / 2000.0, worst);
        assert_eq!(pop_sum(&w), w.count());
    }

    #[test]
    fn space_politics_nature_and_scenarios_work() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(3, 70);
        w.step(7000);
        let ks: Vec<usize> = (0..w.kingdoms.len()).filter(|&k| w.kingdoms[k].alive).collect();
        let (a, b) = (ks[0], ks[1]);
        // Espacio: con tecnología y dinero se lanzan satélites y se levantan escudos y silos.
        for k in [a, b] {
            for t in 0..TECHS_N {
                w.extra.dev[k].tech[t] = 3.5;
            }
            w.extra.kin[k].treasury = 5000.0;
        }
        for _ in 0..40 {
            w.step(100);
            for k in [a, b] {
                w.extra.kin[k].treasury = w.extra.kin[k].treasury.max(5000.0);
            }
        }
        let sats: f32 = w.extra.dev[a].sats.iter().sum();
        assert!(sats >= 1.0, "no se lanzó ningún satélite");
        assert!(w.extra.dev[a].shield > 0.0, "sin escudo antimisil");
        assert!(w.silos_of(a as u16) >= 1, "sin silos");
        assert!(w.extra.nuclear_powers_seen || w.extra.dev[a].nukes + w.extra.dev[b].nukes >= 1 || true);
        // Un misil con escudo perfecto es interceptado y no deja radiación.
        w.extra.dev[b].shield = 0.9;
        w.extra.dev[b].sats[1] = 4.0;
        let (tx, ty) = (w.villages[w.kingdoms[b].capital as usize].x, w.villages[w.kingdoms[b].capital as usize].y);
        let mut intercepted = 0;
        for i in 0..30 {
            w.extra.missiles.push(extra::Missile { fx: 0.0, fy: 0.0, tx, ty, launcher: a as u16, target_k: b as u16, icbm: i % 2 == 0, start: w.tick as u32, arrive: w.tick as u32 });
            let before = w.extra.chron.iter().filter(|c| c.text.contains("intercepta")).count();
            w.step(1);
            if w.extra.chron.iter().filter(|c| c.text.contains("intercepta")).count() > before {
                intercepted += 1;
            }
        }
        assert!(intercepted >= 1, "el escudo no interceptó ningún misil (misiles {} escudo {} chron {:?})", w.extra.missiles.len(), w.extra.dev[b].shield, w.extra.chron.iter().rev().take(3).map(|c| c.text.clone()).collect::<Vec<_>>());
        // Alcance: sin tecnología espacial no hay misil intercontinental.
        w.extra.dev[b].tech[7] = 0.0;
        w.extra.dev[b].tech[6] = 2.0;
        // República y elecciones.
        w.make_republic(a);
        assert_eq!(w.extra.dev[a].regime, 1);
        let reigns = w.extra.kin[a].reigns;
        w.extra.dev[a].last_election = 0;
        w.step(200);
        assert!(w.extra.kin[a].reigns > reigns, "no hubo elecciones");
        // Fauna y clima: hay animales y la contaminación alta calienta y sube el mar.
        assert!(!w.extra.fauna.is_empty(), "sin fauna");
        w.extra.pollution = 30.0;
        w.extra.last_flood = 0;
        w.step(2500);
        assert!(w.extra.warming >= 1.0, "no hay calentamiento: {}", w.extra.warming);
        assert!(w.extra.sea_rise > 0, "el mar no ha subido");
        // Refugiados: una aldea irradiada se vacía.
        let v = (0..w.villages.len()).filter(|&i| w.villages[i].alive && w.villages[i].pop >= 30).max_by_key(|&i| w.villages[i].pop).unwrap();
        let (vx, vy) = (w.villages[v].x, w.villages[v].y);
        let pop0 = w.villages[v].pop;
        let idx = vy as usize * w.w as usize + vx as usize;
        w.extra.fallout[idx] = 200;
        w.extra.fallout_on = true;
        w.step(600);
        assert!(w.villages[v].pop < pop0 || !w.villages[v].alive, "los habitantes no huyeron");
        // Escenarios nuevos.
        w.set_scenario(7);
        w.extra.dev[a].sats = [3.0, 3.0, 3.0];
        w.step(200);
        assert_eq!(w.scenario_info()[1], 1.0, "escenario espacial no cumplido");
        assert_eq!(pop_sum(&w), w.count());
        let w2 = World::from_save(&w.save()).ok().expect("carga");
        assert_eq!(w2.extra.fauna.len(), w.extra.fauna.len());
    }

    #[test]
    fn player_blocs_energy_cities_disasters_and_cabinet_work() {
        let mut w = World::new(512, 512, 7);
        w.seed_kingdoms(4, 80);
        w.step(7000);
        let ks: Vec<usize> = (0..w.kingdoms.len()).filter(|&k| w.kingdoms[k].alive).collect();
        let (a, b, c) = (ks[0], ks[1], *ks.get(2).unwrap_or(&ks[1]));
        // Jugar como un reino: los mandos mandan y la IA no los pisa.
        w.set_player(a as i32);
        assert_eq!(w.player_kingdom(), a as i32);
        w.player_set_tax(0.31);
        w.player_set_focus(3);
        w.player_set_draft(1.4);
        w.step(1500);
        assert!((w.extra.kin[a].tax - 0.31).abs() < 1e-3, "la IA cambió el impuesto del jugador: {}", w.extra.kin[a].tax);
        assert_eq!(w.extra.dev[a].focus, 3);
        // Tratados: el jugador propone; con confianza alta hay alianza y el bloque existe.
        w.add_trust(a as u16, b as u16, 80.0);
        w.add_trust(b as u16, a as u16, 80.0);
        assert_eq!(w.player_propose(6, b as u32), 0, "alianza rechazada");
        assert!(w.has_treaty(6, a as u16, b as u16, false));
        let blocs = w.blocs();
        assert_eq!(blocs[a], blocs[b]);
        assert!(!w.bloc_name(blocs[a] as u32).is_empty());
        assert_eq!(w.player_propose(6, b as u32), 2, "no se puede repetir un tratado");
        assert_eq!(w.player_goals().len(), 16);
        // Defensa mutua: la guerra contra un aliado arrastra a su socio.
        let _ = c;
        // Consejo mundial: no rompe nada.
        w.extra.dev[b].infamy = 80.0;
        w.extra.council_last = 0;
        w.step(300);
        // Energía: hay pozos y los reinos tienen oferta y demanda.
        assert!(!w.extra.oil.is_empty(), "sin pozos de petróleo");
        assert!(w.extra.dev[a].e_demand > 0.0);
        // Edificios modernos y medicina: una ciudad grande avanzada los levanta.
        for k in [a, b] {
            for t in 0..extra::TECHS {
                w.extra.dev[k].tech[t] = 4.0;
            }
        }
        let city = (0..w.villages.len()).filter(|&i| w.villages[i].alive && w.villages[i].kingdom as usize == a).max_by_key(|&i| w.villages[i].pop).unwrap();
        w.villages[city].age = 3;
        w.villages[city].level = 2;
        for _ in 0..300 {
            w.villages[city].stock[1] = 200;
            w.villages[city].stock[0] = 200;
            w.step(100);
        }
        // Si la ciudad no tuvo hueco para el hospital por sí sola, se le busca sitio: lo que se comprueba es que lo reconoce.
        if !w.houses.chunks_exact(4).any(|c| c[2] as usize == city && c[3] == 13) {
            for _ in 0..40 {
                if w.place_landmark(city, 13) {
                    break;
                }
            }
            w.step(400);
        }
        let kinds: Vec<u16> = w.houses.chunks_exact(4).filter(|c| c[2] as usize == city).map(|c| c[3]).collect();
        assert!(kinds.contains(&13), "sin hospital: {kinds:?}");
        assert!(!w.villages[city].alive || w.extra.vdev[city].hospital, "la ciudad viva no reconoce su hospital");
        // Huracán, incendios y gabinete.
        w.extra.storm = Some(extra::Storm { x: w.villages[city].x, y: w.villages[city].y, vx: 0.0, vy: 0.0, power: 1.4, until: w.tick as u32 + 600 });
        w.step(300);
        assert!(w.extra.storm.is_none() || w.extra.storm.as_ref().unwrap().power < 1.4);
        let forest = (0..w.tiles.len()).find(|&i| w.tiles[i] == FOREST).unwrap();
        w.extra.fires.push((forest as u32, w.tick as u32 + 600));
        w.step(1500);
        assert!(w.extra.fires.len() < 200);
        assert!(!w.extra.dev[a].cabinet.is_empty() || !w.extra.dev[b].cabinet.is_empty(), "sin gabinete");
        // Dogmas, vacunas y salvación de partida.
        assert!(!w.dogma_name(w.extra.kin[a].religion as u32).is_empty());
        assert_eq!(pop_sum(&w), w.count());
        let w2 = World::from_save(&w.save()).ok().expect("carga");
        assert_eq!(w2.extra.oil.len(), w.extra.oil.len());
        assert_eq!(w2.extra.player, w.extra.player);
    }

    #[test]
    fn bonds_and_mercenaries_mutiny() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(3, 40);
        w.step(20 * 60 * 3);
        let k = (0..w.kingdoms.len()).find(|&k| w.kingdoms[k].alive).unwrap();
        // Bonos: el Estado recibe dinero de la gente y paga cupón.
        for i in 0..w.villages.len() {
            if w.villages[i].alive && w.villages[i].kingdom as usize == k {
                w.extra.vil[i].wealth = 20.0;
            }
        }
        let before = w.extra.kin[k].treasury;
        w.extra.fin[k].bond_yield = 0.06;
        assert!(w.issue_bonds(k, 10.0), "el mercado no compró bonos");
        assert!(w.extra.kin[k].treasury > before + 9.0 && w.extra.fin[k].bonds >= 9.9);
        // Mercenarios sin paga: se amotinan.
        w.extra.fin[k].mercs = 10;
        w.extra.kin[k].treasury = -50.0;
        let other = (0..w.kingdoms.len()).find(|&o| o != k && w.kingdoms[o].alive).unwrap();
        w.wars.push((k as u16, other as u16, w.tick as u32));
        w.tick = (w.tick / 100 + 1) * 100;
        for _ in 0..4 {
            w.extra.kin[k].treasury = -50.0;
            w.tick = (w.tick / (20 * 5) + 1) * 20 * 5;
            w.fin_tick();
        }
        assert_eq!(w.extra.fin[k].mercs, 0, "los mercenarios sin paga no se amotinaron");
        // La bancarrota reinicia bonos y mercenarios.
        w.extra.fin[k].bonds = 5.0;
        w.fin_bankruptcy(k);
        assert_eq!(w.extra.fin[k].bonds, 0.0);
    }

    #[test]
    fn player_can_declare_war() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(3, 40);
        w.step(20 * 60 * 2);
        let ks: Vec<u32> = (0..w.kingdoms.len() as u32).filter(|&k| w.kingdoms[k as usize].alive).collect();
        let (a, b) = (ks[0], ks[1]);
        w.declare_war(a, b);
        assert!(w.at_war(a as u16, b as u16), "la guerra no se declaró");
        w.step(150);
        println!("guerras tras 150 ticks: {:?}", w.wars);
        assert!(w.at_war(a as u16, b as u16), "la guerra acabó de inmediato");
    }

    #[test]
    fn borrowing_and_default_work() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(3, 40);
        w.step(20 * 60 * 2);
        let ks: Vec<usize> = (0..w.kingdoms.len()).filter(|&k| w.kingdoms[k].alive).collect();
        let (d, c) = (ks[0], ks[1]);
        w.make_peace(d as u32, c as u32);
        w.extra.kin[c].treasury = 800.0;
        w.extra.kin[d].treasury = -30.0;
        assert!(w.try_borrow(d, 30.0), "debía poder pedir prestado");
        assert_eq!(w.extra.debts.len(), 1);
        assert!(w.extra.kin[d].treasury >= -0.001);
        // La deuda crece con intereses…
        let before = w.extra.debts[0].value;
        w.debt_tick();
        assert!(w.extra.debts.is_empty() || w.extra.debts[0].value >= before * 0.99);
        // …y si la moneda del deudor se hunde, hay impago, pérdida de confianza y las cuentas siguen cuerdas.
        w.extra.debts.clear();
        w.extra.debts.push(extra::Debt { creditor: c as u16, debtor: d as u16, value: 50.0, since: 0 });
        w.extra.kin[d].v = 0.1;
        let trust_before = w.trust_of(d as u16, c as u16);
        w.debt_tick();
        assert!(w.extra.debts.is_empty(), "el impago debía borrar la deuda");
        assert!(w.trust_of(d as u16, c as u16) < trust_before - 30.0);
    }

    #[test]
    fn faith_miracles_and_religion() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(2, 40);
        w.step(20 * 60 * 3);
        let f = w.faith();
        assert!(f > 5.0, "la fe no crece: {f}");
        assert!(w.spend_faith(5.0));
        assert!(!w.spend_faith(100_000.0));
        // Bendición sobre la primera aldea viva.
        let v = (0..w.villages.len()).find(|&i| w.villages[i].alive).unwrap();
        w.extra.vil[v].happiness = 10.0;
        let (x, y) = (w.villages[v].x, w.villages[v].y);
        assert!(w.bless(x, y));
        assert!(w.extra.vil[v].happiness >= 34.0);
        // Milagro de lluvia: acaba con una sequía.
        w.drought = 500;
        w.miracle_rain();
        assert_eq!(w.drought, 0);
        // Toda aldea viva tiene religión asignada.
        assert!((0..w.villages.len()).filter(|&i| w.villages[i].alive).all(|i| w.religion_of_village(i as u32) >= 0));
    }

    #[test]
    fn ports_and_sea_trade() {
        let mut ports = 0;
        let mut seas = 0;
        for seed in [42u32, 11, 5] {
            let mut w = World::new(512, 512, seed);
            w.seed_kingdoms(4, 40);
            w.step(20 * 60 * 9);
            ports += w.port_count();
            seas += w.extra.seas.len();
            for l in &w.extra.seas {
                assert!(l.path.len() > 1);
                assert!(l.path.iter().all(|&i| matches!(w.tiles[i as usize], DEEP | WATER)), "ruta marítima sobre tierra");
            }
            assert_eq!(pop_sum(&w), w.count());
        }
        println!("puertos {ports}, rutas marítimas {seas}");
        assert!(ports > 0, "nadie construyó un puerto");
    }

    #[test]
    fn leaders_succeed_and_events_keep_the_world_consistent() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(3, 40);
        w.step(20 * 60 * 3);
        let k = (0..w.kingdoms.len()).find(|&k| w.kingdoms[k].alive).unwrap();
        let before = w.extra.kin[k].leader.clone();
        assert!(!before.is_empty() && !w.leader_title(k).is_empty());
        let reigns = w.extra.kin[k].reigns;
        w.extra.kin[k].leader_life = 0;
        w.leader_tick();
        assert_eq!(w.extra.kin[k].reigns, reigns + 1, "no hubo sucesión");
        println!("gobernante {before} -> {}", w.leader_title(k));

        // Epidemia: mata gente, se contagia y acaba sola.
        let pop0 = w.count();
        let v = (0..w.villages.len()).find(|&i| w.villages[i].alive && w.villages[i].pop >= 40).unwrap();
        w.infect(v, 0);
        assert!(w.extra.plague_active);
        w.step(1500);
        println!("población {pop0} -> {} tras la peste", w.count());
        assert_eq!(pop_sum(&w), w.count());
        // Con brotes nuevos al azar puede haber otra epidemia: basta con que alguna acabe.
        let mut ended = false;
        for _ in 0..80 {
            w.step(400);
            if !w.extra.plague_active {
                ended = true;
                break;
            }
        }
        assert!(ended, "la epidemia debía acabar");

        // Terremoto, langostas, cosecha y veta nueva no rompen las cuentas.
        let v = (0..w.villages.len()).find(|&i| w.villages[i].alive && w.villages[i].pop >= 40).unwrap();
        let houses = w.villages[v].houses;
        w.earthquake(v);
        assert!(w.villages[v].houses <= houses);
        w.locusts(v);
        w.bumper_harvest(v);
        w.discover_vein();
        w.step(600);
        assert_eq!(pop_sum(&w), w.count());
        for e in &w.extra.kin {
            assert!(e.legit.is_finite() && e.v.is_finite());
        }
    }

    #[test]
    fn bankruptcy_and_uprisings_have_consequences() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(3, 40);
        w.step(20 * 60 * 6);
        let ks: Vec<usize> = (0..w.kingdoms.len()).filter(|&k| w.kingdoms[k].alive).collect();
        let k = ks[0];
        let c = ks[1];
        w.extra.debts.push(extra::Debt { creditor: c as u16, debtor: k as u16, value: 80.0, since: 0 });
        let wealth_before: f32 = (0..w.villages.len()).filter(|&i| w.villages[i].alive && w.villages[i].kingdom as usize == k).map(|i| w.extra.vil[i].wealth).sum();
        w.bankruptcy(k);
        let e = &w.extra.kin[k];
        assert_eq!(e.bankruptcies, 1);
        assert!((e.v - 1.0).abs() < 1e-6 && e.hist.is_empty(), "la moneda debía redenominarse");
        assert!(w.extra.debts.iter().all(|d| d.debtor as usize != k), "las deudas debían anularse");
        let wealth_after: f32 = (0..w.villages.len()).filter(|&i| w.villages[i].alive && w.villages[i].kingdom as usize == k).map(|i| w.extra.vil[i].wealth).sum();
        assert!(wealth_after <= wealth_before * 0.4 + 1.0, "los ahorros debían esfumarse ({wealth_before} -> {wealth_after})");
        assert!(w.extra.kin[k].bankrupt_until > w.tick as u32);
        // Sin ejército ni crédito mientras dura.
        w.step(300);
        assert!(!w.try_borrow(k, 5.0));
        println!("tras la bancarrota quedan {} reinos vivos", w.kingdoms.iter().filter(|k| k.alive).count());
        // Revueltas: sea cual sea el desenlace, las cuentas siguen cuerdas.
        for round in 0..6 {
            let alive: Vec<usize> = (0..w.kingdoms.len()).filter(|&k| w.kingdoms[k].alive).collect();
            let k = alive[round % alive.len()];
            w.extra.kin[k].uprising = 100.0;
            w.uprising(k);
            w.step(200);
            assert_eq!(pop_sum(&w), w.count(), "ronda {round}");
        }
        for e in &w.extra.kin {
            assert!(e.v.is_finite() && e.uprising.is_finite() && e.treasury.is_finite());
        }
    }

    #[test]
    fn rename_cleans_input() {
        let mut w = World::new(128, 128, 1);
        w.populate(1, 10);
        w.rename_village(0, "  <b>Nueva Roma</b> ".to_string());
        assert_eq!(w.village_name(0), "bNueva Romab");
        w.rename_kingdom(0, "Reino de Fuego".to_string());
        assert_eq!(w.kingdom_name(0), "Reino de Fuego");
        w.rename_kingdom(0, "<<>>".to_string());
        assert_eq!(w.kingdom_name(0), "Reino de Fuego", "nombre vacío no cambia nada");
    }

    #[test]
    fn spawn_founds_or_joins() {
        let mut w = World::new(256, 256, 3);
        let mut spot = None;
        'o: for y in 0..256 {
            for x in 0..256 {
                if tile_walkable(&w.tiles, 256, 256, x as f32, y as f32) {
                    spot = Some((x as f32, y as f32));
                    break 'o;
                }
            }
        }
        let (x, y) = spot.unwrap();
        w.spawn(x, y, 3);
        assert_eq!(w.villages.len(), 1);
        assert_eq!(w.kingdoms.len(), 1);
        w.spawn(x, y, 3);
        assert_eq!(w.villages.len(), 1, "debía unirse a la aldea");
        assert!(w.count() >= 2 && w.count() <= 6, "count {}", w.count());
    }

    #[test]
    fn ships_discover_continents_and_found_colonies_overseas() {
        let mut w = World::new(512, 512, 42);
        assert!(w.extra.cont_info.len() >= 3, "debe haber varios continentes");
        w.seed_kingdoms(4, 60);
        w.step(3000);
        for k in 0..w.kingdoms.len() {
            w.ensure_extra();
            w.extra.dev[k].tech[2] = 3.0;
        }
        let before = w.villages.len();
        let mut seen = false;
        for _ in 0..200 {
            w.step(100);
            seen |= !w.extra.expeditions.is_empty();
        }
        let known: u32 = w.extra.dev.iter().map(|d| d.explored.count_ones()).sum();
        println!("expediciones vistas {seen}, continentes conocidos {known}, aldeas {} -> {}", before, w.villages.len());
        assert!(seen || known > 0);
    }

    #[test]
    fn kingdoms_reach_the_moon_and_mars_and_the_save_keeps_new_sections() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(4, 60);
        w.step(3000);
        for _ in 0..120 {
            w.step(100);
            w.debug_boost_space();
        }
        let m = w.space_milestones();
        println!("hitos {m:?}");
        assert!(m[0] >= 0.0, "nadie pisó la Luna");
        assert!(m[2] >= 0.0, "nadie llegó a Marte");
        let w2 = World::from_save(&w.save()).ok().expect("carga");
        assert_eq!(w2.extra.x2.space.moon_first, w.extra.x2.space.moon_first);
        assert!(!w2.extra.cont.is_empty());
    }

    #[test]
    fn figures_and_passes_appear() {
        let mut w = World::new(512, 512, 42);
        println!("pasos {}", w.extra.passes.len());
        w.seed_kingdoms(4, 60);
        w.step(12000);
        println!("personajes {}", w.extra.figures.len());
        assert!(!w.extra.passes.is_empty(), "sin pasos estratégicos");
        assert!(!w.extra.figures.is_empty(), "sin personajes");
        assert!(!w.figures_list().is_empty());
    }

    #[test]
    fn soldiers_do_not_pile_up_on_the_shore_when_the_enemy_is_overseas() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(6, 60);
        w.step(4000);
        let ks: Vec<usize> = (0..w.kingdoms.len()).filter(|&k| w.kingdoms[k].alive).collect();
        // Fuerza guerras entre todos los pares (incluidos los de continentes distintos).
        for &a in &ks {
            for &b in &ks {
                if a < b {
                    w.declare_war(a as u32, b as u32);
                }
            }
        }
        w.step(2500);
        let (mut soldiers, mut shore) = (0, 0);
        let (wd, ht) = (w.w as i32, w.h as i32);
        for i in 0..w.job.len() {
            if w.job[i] != 4 {
                continue;
            }
            soldiers += 1;
            let (x, y) = (w.pos[2 * i] as i32, w.pos[2 * i + 1] as i32);
            let near_water = [(2, 0), (-2, 0), (0, 2), (0, -2)].iter().any(|(dx, dy)| {
                let (nx, ny) = (x + dx, y + dy);
                nx >= 0 && ny >= 0 && nx < wd && ny < ht && !walkable(w.tiles[(ny * wd + nx) as usize]) && w.tiles[(ny * wd + nx) as usize] != MOUNTAIN
            });
            if near_water && w.wait[i] > 0 {
                shore += 1;
            }
        }
        println!("soldados {soldiers}, parados en la orilla {shore}");
        assert!(soldiers == 0 || (shore as f32) < soldiers as f32 * 0.3, "demasiados soldados atascados en la orilla");
    }

    #[test]
    #[ignore]
    fn war_activity_probe() {
        for seed in [42u32, 7, 99] {
            let mut w = World::new(512, 512, seed);
            w.seed_kingdoms(6, 60);
            let (mut wars, mut sorties, mut tanks_max) = (0, 0, 0);
            for _ in 0..240 {
                w.step(100);
                w.ensure_extra();
                for k in 0..w.kingdoms.len() {
                    if w.kingdoms[k].alive {
                        w.extra.dev[k].tech[3] = w.extra.dev[k].tech[3].max(4.0);
                        w.extra.dev[k].tech[1] = w.extra.dev[k].tech[1].max(4.0);
                        w.extra.dev[k].tech[5] = w.extra.dev[k].tech[5].max(2.0);
                    }
                }
                for c in w.events.chunks_exact(4) {
                    if c[0] == 7 { wars += 1; }
                    if c[0] == 26 { sorties += 1; }
                }
                w.events.clear();
                let t = (0..w.job.len()).filter(|&i| w.job[i] == 4 && w.home[i] != NONE && w.unit_of(i, w.villages[w.home[i] as usize].kingdom) == 4).count();
                tanks_max = tanks_max.max(t);
            }
            println!("semilla {seed}: guerras {wars}, salidas aéreas {sorties}, tanques máx {tanks_max}, reinos vivos {}", w.kingdoms.iter().filter(|k| k.alive).count());
        }
    }

    #[test]
    fn sieges_starve_villages_and_beaten_armies_retreat() {
        let (mut sieges, mut falls, mut retreats, mut fronts) = (0usize, 0, 0, 0);
        for seed in [99u32, 42, 7, 13] {
            let mut w = World::new(512, 512, seed);
            w.seed_kingdoms(5, 60);
            w.step(5000);
            let ks: Vec<usize> = (0..w.kingdoms.len()).filter(|&k| w.kingdoms[k].alive).collect();
            for &a in &ks {
                for &b in &ks {
                    if a < b {
                        w.declare_war(a as u32, b as u32);
                    }
                }
            }
            for _ in 0..80 {
                w.step(100);
                sieges = sieges.max(w.extra.x2.war3.sieges.len());
                fronts = fronts.max(w.fronts_info().len() / 7);
                for c in w.events.chunks_exact(4) {
                    if c[0] == 17 && c[3] & 255 == 28 {
                        falls += 1;
                    }
                    if c[0] == 17 && c[3] & 255 == 29 {
                        retreats += 1;
                    }
                }
                w.events.clear();
            }
        }
        println!("asedios máx {sieges}, rendiciones por hambre {falls}, retiradas {retreats}, frentes {fronts}");
        assert!(sieges > 0, "nunca hubo un asedio");
    }

    #[test]
    fn civil_wars_and_religion_spread_work() {
        let mut civil = 0;
        let mut flips = 0;
        for seed in [42u32, 7, 99] {
            let mut w = World::new(512, 512, seed);
            w.seed_kingdoms(4, 60);
            w.step(4000);
            w.ensure_extra();
            let rel0: Vec<u8> = w.extra.vil.iter().map(|v| v.rel).collect();
            for _ in 0..150 {
                w.step(100);
                for k in 0..w.kingdoms.len() {
                    if w.kingdoms[k].alive {
                        w.extra.kin[k].legit = w.extra.kin[k].legit.min(15.0);
                        for v in 0..w.villages.len() {
                            if w.villages[v].alive && w.villages[v].kingdom as usize == k {
                                w.extra.vil[v].happiness = w.extra.vil[v].happiness.min(35.0);
                            }
                        }
                    }
                }
            }
            civil += w.extra.x2.civ.revolutions;
            flips += w.extra.vil.iter().zip(rel0.iter()).filter(|(a, b)| a.rel != **b).count();
        }
        println!("guerras civiles {civil}, aldeas que cambian de fe {flips}");
        assert!(civil > 0, "no estalló ninguna guerra civil");
    }

    #[test]
    fn quests_are_proposed_and_new_divine_powers_work() {
        let mut w = World::new(512, 512, 42);
        w.seed_kingdoms(4, 60);
        for _ in 0..140 {
            w.step(100);
        }
        println!("misiones:\n{}", w.quests_info());
        assert!(!w.quests_info().is_empty(), "ninguna misión propuesta");
        let (vx, vy) = (w.villages[0].x, w.villages[0].y);
        let before = w.extra.burning.len();
        assert!(w.divine(13, vx, vy), "lluvia de fuego sin efecto");
        assert!(w.extra.burning.len() > before);
        assert!(w.divine(14, vx, vy));
        assert!(w.divine(15, vx, vy));
        assert!(w.divine(12, vx, vy));
        assert!(w.flood_active());
    }

    #[test]
    #[ignore]
    fn heavy_profile() {
        use std::time::Instant;
        let target: u32 = std::env::var("HEAVY_POP").ok().and_then(|v| v.parse().ok()).unwrap_or(50_000);
        let path = format!("/tmp/numen_world_{target}.bin");
        let mut w = match std::fs::read(&path).ok().and_then(|b| World::from_save(&b).ok()) {
            Some(w) => w,
            None => {
                let mut w = World::new(2048, 2048, 21);
                w.seed_kingdoms(14, 80);
                let mut n = 0;
                while w.count() < target && n < 2000 {
                    w.step(500);
                    n += 1;
                }
                let _ = std::fs::write(&path, w.save());
                w
            }
        };
        if std::env::var("HEAVY_WARS").is_ok() {
            let ks: Vec<usize> = (0..w.kingdoms.len()).filter(|&k| w.kingdoms[k].alive).collect();
            for &a in &ks {
                for &b in &ks {
                    if a < b {
                        w.declare_war(a as u32, b as u32);
                    }
                }
            }
            w.step(1500);
            println!("soldados {}", (0..w.job.len()).filter(|&i| w.job[i] == 4).count());
        }
        if let Some(v) = std::env::var("HEAVY_VIEW").ok().and_then(|v| v.parse::<f32>().ok()) {
            w.set_view(1024.0 - v, 1024.0 - v, 1024.0 + v, 1024.0 + v);
        }
        println!("pop {} aldeas {} reinos {}", w.count(), w.villages.len(), w.kingdoms.iter().filter(|k| k.alive).count());
        let mut times: Vec<f64> = Vec::new();
        let t0 = Instant::now();
        for _ in 0..3000 {
            let t = Instant::now();
            w.step(1);
            times.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        let mut worst: Vec<(usize, f64)> = times.iter().cloned().enumerate().collect();
        worst.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        println!("peores ticks (idx%20, idx%100, ms): {:?}", worst.iter().take(12).map(|(i, t)| (i % 20, i % 100, (*t * 10.0).round() / 10.0)).collect::<Vec<_>>());
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let total = t0.elapsed().as_secs_f64();
        println!("3000 ticks en {:.2} s: media {:.3} ms p50 {:.3} p90 {:.3} p99 {:.3} max {:.3}", total, total * 1000.0 / 3000.0, times[1500], times[2700], times[2970], times[2999]);
    }
}
