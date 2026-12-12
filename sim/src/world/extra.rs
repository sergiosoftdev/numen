use serde::{Deserialize, Serialize};

/// Versión del bloque de estado extra. Si cambia, un guardado viejo se abre igual y este bloque se reinicia.
pub const EXTRA_VER: u32 = 23;

/// Bienes que se producen, almacenan y comercian.
pub const GOODS: usize = 8;
pub const GOOD_NAMES: [&str; GOODS] = ["Comida", "Madera", "Piedra", "Cobre", "Hierro", "Carbón", "Herramientas", "Armas"];
/// Precio de referencia de cada bien (unidades abstractas de valor).
pub const BASE_PRICE: [f32; GOODS] = [1.0, 1.2, 1.5, 3.5, 4.5, 2.5, 9.0, 14.0];

/// Estado que no vive en `Village` para no tocar su formato de guardado.
#[derive(Serialize, Deserialize, Clone)]
pub struct VillageEx {
    /// Contento de la población, de 0 a 100.
    pub happiness: f32,
    /// Segundos de simulación seguidos con el contento muy bajo.
    pub unrest: u32,
    /// Tick en que fue conquistada por última vez.
    pub conquered: u32,
    /// Tile de la plaza delante del ayuntamiento (u32::MAX si no hay).
    pub front: u32,
    /// Espera antes de volver a buscar una conexión por carretera.
    pub link_wait: u32,
    /// Religión de la aldea (255 = aún sin asignar).
    pub rel: u8,
    /// Tile de agua pegado al puerto de la aldea (u32::MAX si no tiene puerto).
    pub dock: u32,
    /// Espera antes de volver a buscar una ruta marítima.
    pub sea_wait: u32,
    /// Epidemia en la aldea hasta este tick (0 = sana) e inmunidad posterior.
    pub plague_until: u32,
    pub immune_until: u32,
    /// Herramientas y armas fabricadas.
    pub goods: [f32; 2],
    /// Dinero de la aldea (de momento en unidades de valor; las monedas llegan después).
    pub wealth: f32,
    /// Precio local de cada bien.
    pub price: [f32; GOODS],
    /// Mercancía comprada y vendida por carretera (media móvil por segundo).
    pub trade_in: f32,
    pub trade_out: f32,
}

impl Default for VillageEx {
    fn default() -> Self {
        VillageEx {
            happiness: 70.0,
            unrest: 0,
            conquered: 0,
            front: u32::MAX,
            link_wait: 0,
            rel: 255,
            dock: u32::MAX,
            sea_wait: 0,
            plague_until: 0,
            immune_until: 0,
            goods: [0.0; 2],
            wealth: 6.0,
            price: BASE_PRICE,
            trade_in: 0.0,
            trade_out: 0.0,
        }
    }
}

/// Carretera entre dos aldeas del mismo reino, que se va construyendo tile a tile.
#[derive(Serialize, Deserialize, Clone)]
pub struct RoadLink {
    pub a: u16,
    pub b: u16,
    pub path: Vec<u32>,
    pub built: u32,
    /// Mercancía que pasa por la ruta (media móvil).
    pub traffic: f32,
}

pub struct AStar {
    pub g: Vec<f32>,
    pub stamp: Vec<u32>,
    pub parent: Vec<u32>,
    pub cur: u32,
}

impl AStar {
    pub fn new(n: usize) -> Self {
        AStar { g: vec![0.0; n], stamp: vec![0; n], parent: vec![u32::MAX; n], cur: 0 }
    }
}

impl Default for AStar {
    fn default() -> Self {
        AStar { g: Vec::new(), stamp: Vec::new(), parent: Vec::new(), cur: 0 }
    }
}

/// Distancia a pie de cada tile a una aldea objetivo: los ejércitos la bajan como una ladera.
pub struct Flow {
    pub village: u16,
    pub used: u32,
    pub dist: Vec<u16>,
}

/// Tratado entre dos reinos. kind: 1 libre comercio, 2 unión aduanera, 3 embargo de `a` a `b`, 4 arancel de `a` a `b`.
#[derive(Serialize, Deserialize, Clone)]
pub struct Treaty {
    pub a: u16,
    pub b: u16,
    pub kind: u8,
    pub since: u32,
}

/// Deuda de `debtor` con `creditor`, en valor.
#[derive(Serialize, Deserialize, Clone)]
pub struct Debt {
    pub creditor: u16,
    pub debtor: u16,
    pub value: f32,
    pub since: u32,
}

/// Moneda y hacienda de un reino. La moneda siempre está respaldada por materiales de su reserva.
#[derive(Serialize, Deserialize, Clone)]
pub struct KingdomEx {
    /// Nombre de la moneda (índice en la lista de nombres de monedas).
    pub coin: u8,
    /// Carácter del gobierno: 0 belicista, 1 mercantil, 2 aislacionista, 3 expansionista.
    pub character: u8,
    /// Política actual: 0 equilibrada, 1 imprime dinero, 2 sube impuestos, 3 vende reservas, 4 austeridad.
    pub policy: u8,
    /// Impuesto sobre la riqueza y el comercio (0,03 a 0,35).
    pub tax: f32,
    /// Dinero en circulación (unidades de la moneda).
    pub money: f32,
    /// Caja del tesoro, en unidades de la moneda.
    pub treasury: f32,
    /// Reservas físicas que respaldan la moneda.
    pub reserve: [f32; GOODS],
    /// Reservas en divisas, en valor.
    pub fx: f32,
    /// Valor actual de una unidad de la moneda (en valor mundial).
    pub v: f32,
    /// Prima o descuento por confianza y balanza comercial.
    pub prem: f32,
    /// Exportaciones e importaciones del periodo, en valor.
    pub exports: f32,
    pub imports: f32,
    /// Historial del valor de la moneda.
    pub hist: Vec<f32>,
    /// Religión oficial del reino.
    pub religion: u8,
    /// Gobernante: nombre, rasgo (0 guerrero, 1 sabio, 2 comerciante, 3 piadoso, 4 tirano, 5 justo), sexo,
    /// cuándo nació, cuánto vive, desde cuándo reina y cuántos gobernantes ha habido.
    pub leader: String,
    pub leader_trait: u8,
    pub leader_female: bool,
    pub leader_born: u32,
    pub leader_life: u32,
    pub leader_since: u32,
    pub reigns: u32,
    /// Legitimidad del gobernante (0 a 100).
    pub legit: f32,
    /// Malestar popular acumulado (0 a 100): al llegar a 100 estalla la revuelta.
    pub uprising: f32,
    /// Periodos seguidos de insolvencia y bancarrotas sufridas; durante `bankrupt_until` no hay ejército ni crédito.
    pub insolvent: u32,
    pub bankruptcies: u32,
    pub bankrupt_until: u32,
    pub last_protest: u32,
    /// Último tick con aviso de crisis, y si está en crisis.
    pub crisis: bool,
    pub last_event: u32,
}

impl Default for KingdomEx {
    fn default() -> Self {
        KingdomEx {
            coin: 0,
            character: 0,
            policy: 0,
            tax: 0.08,
            money: 40.0,
            treasury: 4.0,
            reserve: [0.0; GOODS],
            fx: 40.0,
            v: 1.0,
            prem: 0.0,
            exports: 0.0,
            imports: 0.0,
            hist: Vec::new(),
            religion: 0,
            leader: String::new(),
            leader_trait: 0,
            leader_female: false,
            leader_born: 0,
            leader_life: 16000,
            leader_since: 0,
            reigns: 1,
            legit: 70.0,
            uprising: 0.0,
            insolvent: 0,
            bankruptcies: 0,
            bankrupt_until: 0,
            last_protest: 0,
            crisis: false,
            last_event: 0,
        }
    }
}

/// Finanzas ampliadas de un reino: banco central, metales, bonos, mercenarios, subsidios y mercado negro.
#[derive(Serialize, Deserialize, Clone)]
pub struct KingdomFin {
    /// Tipo de interés del banco central (por año).
    pub rate: f32,
    /// Oro y plata en las arcas (unidades de metal).
    pub gold: f32,
    pub silver: f32,
    /// Patrón monetario: 0 mixto, 1 oro, 2 plata.
    pub standard: u8,
    /// Volumen de contrabando y de impuestos evadidos en el periodo (media móvil, en valor).
    pub black: f32,
    pub evaded: f32,
    /// PIB estimado (media móvil), el del periodo anterior, paro y desigualdad (Gini).
    pub gdp: f32,
    pub gdp_prev: f32,
    pub unemployment: f32,
    pub gini: f32,
    /// Inflación del periodo (pérdida de valor de la moneda, media móvil).
    pub inflation: f32,
    /// Bonos del Estado en manos de la gente (valor nominal en moneda) y su rendimiento anual.
    pub bonds: f32,
    pub bond_yield: f32,
    /// Mercenarios contratados y periodos seguidos sin pagarles.
    pub mercs: u32,
    pub merc_unpaid: u8,
    /// Subsidio a la comida y precio máximo de la comida.
    pub subsidy: bool,
    pub cap: bool,
    pub last_event: u32,
    /// Último tipo de interés anunciado.
    pub rate_pub: f32,
    /// Series históricas por periodo: PIB, tipo de interés, paro, desigualdad.
    pub series: [Vec<f32>; 4],
}

impl Default for KingdomFin {
    fn default() -> Self {
        KingdomFin {
            rate: 0.04,
            gold: 0.0,
            silver: 0.0,
            standard: 0,
            black: 0.0,
            evaded: 0.0,
            gdp: 0.0,
            gdp_prev: 0.0,
            unemployment: 0.0,
            gini: 0.0,
            inflation: 0.0,
            bonds: 0.0,
            bond_yield: 0.05,
            mercs: 0,
            merc_unpaid: 0,
            subsidy: false,
            cap: false,
            last_event: 0,
            rate_pub: 0.04,
            series: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
        }
    }
}

/// Gremio de una aldea: influencia (0 a 1) y huelga en curso.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct VillageFin {
    pub guild: f32,
    pub strike_until: u32,
    pub last_strike: u32,
    /// Mercenarios que esta aldea aporta como soldados extra.
    pub merc: u32,
}

/// Campaña militar de un reino en guerra: estrategia, objetivo, moral del ejército.
#[derive(Serialize, Deserialize, Clone)]
pub struct Campaign {
    pub strat: u8,
    pub target: u16,
    pub morale: f32,
    pub since: u32,
    pub last_msg: u32,
}

impl Default for Campaign {
    fn default() -> Self {
        Campaign { strat: 1, target: u16::MAX, morale: 50.0, since: 0, last_msg: 0 }
    }
}

/// Técnicas: 0 agricultura, 1 metalurgia, 2 navegación, 3 pólvora, 4 imprenta, 5 aviación, 6 energía atómica, 7 espacial (nivel 0 a 5 con decimales).
pub const TECHS: usize = 8;
pub const NO_CULT: u16 = u16::MAX;

/// Desarrollo de un reino: técnica, cultura, espías, flota y cuarentena.
#[derive(Serialize, Deserialize, Clone)]
pub struct KingdomDev {
    /// Continentes conocidos (bit = id del continente).
    pub explored: u64,
    pub tech: [f32; TECHS],
    pub culture: u16,
    pub spies: f32,
    pub fleet: f32,
    pub quarantine_until: u32,
    pub blockade_until: u32,
    pub last_naval: u32,
    pub last_spy: u32,
    pub mix_since: u32,
    /// General en campaña: nombre, rasgo (0 audaz, 1 cauto, 2 estratega, 3 carismático), victorias y desde cuándo.
    pub general: String,
    pub gen_trait: u8,
    pub gen_wins: u16,
    pub gen_since: u32,
    /// Suministros del ejército (0 a 100).
    pub supply: f32,
    /// Dinastía, heredero designado (nombre, rasgo, mujer) y gobernantes anteriores ("Nombre (años)").
    pub dynasty: String,
    pub heir: String,
    pub heir_trait: u8,
    pub heir_female: bool,
    pub lineage: Vec<String>,
    /// Existencias de lujo (sal, vino, seda, especias), producción del periodo y monopolio (bit por bien).
    pub lux: [f32; 4],
    pub lux_prod: [f32; 4],
    pub monopoly: u8,
    /// Compañía comercial del reino (vacío si no tiene), sus ingresos acumulados y si el reino está asegurado.
    pub company: String,
    pub company_gain: f32,
    pub insured: bool,
    /// Mala fama (0 a 100), fuerza aérea, bombas atómicas, leyes de guerra firmadas (bit 0 convención, bit 1 no proliferación).
    pub infamy: f32,
    pub air: f32,
    pub nukes: u8,
    pub signed: u8,
    pub last_air: u32,
    pub last_nuke: u32,
    /// Satélites en órbita (reconocimiento, alerta temprana, comunicaciones), escudo antimisil (0 a 0,9) y último lanzamiento.
    pub sats: [f32; 3],
    pub shield: f32,
    pub last_sat: u32,
    pub last_shield: u32,
    /// Régimen (0 monarquía, 1 república), apoyo de los partidos (conservador, liberal, nacionalista) y última elección.
    pub regime: u8,
    pub parties: [f32; 3],
    pub last_election: u32,
    pub last_gstrike: u32,
    /// Foco de investigación elegido por el jugador (255 = ninguno) y multiplicador de reclutamiento.
    pub focus: u8,
    pub draft_mult: f32,
    /// Gabinete: (cargo, nombre, lealtad 0 a 1), vacuna en desarrollo y energía (carbón, petróleo, renovables).
    pub cabinet: Vec<(String, String, f32)>,
    pub vaccine: f32,
    pub energy: [f32; 3],
    pub e_demand: f32,
    pub e_supply: f32,
    pub crisis_until: u32,
    pub last_plot: u32,
    pub renew: f32,
}

impl Default for KingdomDev {
    fn default() -> Self {
        KingdomDev {
            explored: 0,
            tech: [0.0; TECHS],
            culture: NO_CULT,
            spies: 5.0,
            fleet: 0.0,
            quarantine_until: 0,
            blockade_until: 0,
            last_naval: 0,
            last_spy: 0,
            mix_since: 0,
            general: String::new(),
            gen_trait: 0,
            gen_wins: 0,
            gen_since: 0,
            supply: 70.0,
            dynasty: String::new(),
            heir: String::new(),
            heir_trait: 0,
            heir_female: false,
            lineage: Vec::new(),
            lux: [0.0; 4],
            lux_prod: [0.0; 4],
            monopoly: 0,
            company: String::new(),
            company_gain: 0.0,
            insured: false,
            infamy: 0.0,
            air: 0.0,
            nukes: 0,
            signed: 0,
            last_air: 0,
            last_nuke: 0,
            sats: [0.0; 3],
            shield: 0.0,
            last_sat: 0,
            last_shield: 0,
            regime: 0,
            parties: [1.0; 3],
            last_election: 0,
            last_gstrike: 0,
            focus: 255,
            draft_mult: 1.0,
            cabinet: Vec::new(),
            vaccine: 0.0,
            energy: [0.0; 3],
            e_demand: 0.0,
            e_supply: 0.0,
            crisis_until: 0,
            last_plot: 0,
            renew: 0.0,
        }
    }
}

/// Cultura y fortificación de una aldea.
#[derive(Serialize, Deserialize, Clone)]
pub struct VillageDev {
    pub culture: u16,
    /// Progreso de asimilación a la cultura del reino (0 a 1).
    pub assim: f32,
    pub walls: u8,
    pub last_wall: u32,
    /// Reserva de pesca y de caza cerca de la aldea (0 a 100).
    pub fish: f32,
    pub game: f32,
    pub hospital: bool,
    pub stadium: bool,
}

impl Default for VillageDev {
    fn default() -> Self {
        VillageDev { culture: NO_CULT, assim: 0.0, walls: 0, last_wall: 0, fish: 70.0, game: 70.0, hospital: false, stadium: false }
    }
}

/// Cultura (y lengua): nace con un reino o de la fusión de dos.
#[derive(Serialize, Deserialize, Clone)]
pub struct Culture {
    pub name: String,
    pub born: u32,
}

/// Operación encubierta: víctima, a quién se acusó, quién fue de verdad y cuándo.
#[derive(Serialize, Deserialize, Clone)]
pub struct Covert {
    pub victim: u16,
    pub accused: u16,
    pub author: u16,
    pub tick: u32,
}

/// Entrada de la crónica del mundo.
#[derive(Serialize, Deserialize, Clone)]
pub struct Chron {
    pub tick: u32,
    pub kind: u8,
    pub text: String,
}

/// Ruina que deja una aldea muerta (0) o un campo de batalla con cementerio (1).
#[derive(Serialize, Deserialize, Clone)]
pub struct Ruin {
    pub x: u16,
    pub y: u16,
    pub kind: u8,
    pub tick: u32,
}

/// Animal salvaje: 0 ciervo, 1 lobo, 2 jabalí, 3 ave, 4 banco de peces.
#[derive(Serialize, Deserialize, Clone)]
pub struct Animal {
    pub x: f32,
    pub y: f32,
    pub kind: u8,
    pub dir: f32,
}

/// Yacimiento de petróleo: pozo con reservas y reino que lo explota (u16::MAX = nadie).
#[derive(Serialize, Deserialize, Clone)]
pub struct Oil {
    pub x: u16,
    pub y: u16,
    pub reserve: f32,
    pub owner: u16,
}

/// Huracán: posición, velocidad (tiles por pulso), fuerza y cuándo se disipa.
#[derive(Serialize, Deserialize, Clone)]
pub struct Storm {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub power: f32,
    pub until: u32,
}

/// Salida de una escuadrilla: sale de una base aérea, bombardea el objetivo y regresa.
#[derive(Serialize, Deserialize, Clone)]
pub struct Sortie {
    pub k: u16,
    pub base: u16,
    pub target: u16,
    pub n: u16,
    pub lost: u16,
    pub civil: bool,
    pub start: u32,
    pub arrive: u32,
    pub back: u32,
    pub bombed: bool,
}

/// Misil nuclear en vuelo.
#[derive(Serialize, Deserialize, Clone)]
pub struct Missile {
    pub fx: f32,
    pub fy: f32,
    pub tx: f32,
    pub ty: f32,
    pub launcher: u16,
    pub target_k: u16,
    /// 1 si es un misil intercontinental (blanco a más de 150 tiles).
    pub icbm: bool,
    pub start: u32,
    pub arrive: u32,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Climate {
    /// 0 templado, 1 gran sequía, 2 pequeña edad de hielo, 3 calentamiento, 4 invierno volcánico.
    pub phase: u8,
    pub until: u32,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Extra {
    pub ver: u32,
    /// Edificios en llamas por la guerra: (x, y de la casa, aldea, tick en que prendieron). Se derrumban al cabo de un rato.
    pub burning: Vec<(u16, u16, u16, u32)>,
    /// Personajes con nombre que dejan huella: héroes, profetas, sabios y descubridores.
    pub figures: Vec<Figure>,
    /// Pasos estratégicos (istmos y puertos de montaña) detectados en el mapa: [x, y, tipo].
    #[serde(skip)]
    pub passes: Vec<(u16, u16, u8)>,
    /// Estado nuevo en secciones independientes: añadir cosas aquí no rompe los guardados (ver ext2.rs).
    #[serde(skip)]
    pub x2: super::ext2::Ext2,
    /// Expediciones marítimas en ruta (exploración y colonias de ultramar).
    pub expeditions: Vec<Expedition>,
    /// Continente de cada tile (0 = mar, isla menor o sin nombre) y datos de cada uno: [x ancla, y ancla, tiles].
    #[serde(skip)]
    pub cont: Vec<u8>,
    #[serde(skip)]
    pub cont_info: Vec<(f32, f32, u32)>,
    /// Tiles de río (índices ordenados): se guardan porque los lagos ya están en el terreno.
    pub rivers: Vec<u32>,
    pub kin: Vec<KingdomEx>,
    /// Fe del jugador: se gana con la población y se gasta en poderes.
    pub faith: f32,
    /// Hay una epidemia en curso (para avisar solo al empezar y al acabar).
    pub plague_active: bool,
    pub treaties: Vec<Treaty>,
    pub debts: Vec<Debt>,
    /// Confianza entre reinos: (a, b, valor de -100 a 100).
    pub trust: Vec<(u16, u16, f32)>,
    /// Nivel de camino por tile: 0 nada, 1 tierra, 2 grava, 3 piedra, 4 empedrado.
    pub road: Vec<u8>,
    /// Un bit por tile con carretera (cabe en caché; se rehace al cambiar `road_version`). No se guarda.
    #[serde(skip)]
    pub road_bits: Vec<u64>,
    /// Estado del pulso económico repartido: factor agrícola del ciclo e intentos de colonia ya gastados. No se guardan.
    #[serde(skip)]
    pub farm_f: f32,
    /// Rectángulo visible (x0, y0, x1, y1) que manda la cámara: lo que queda fuera se simula a baja resolución. Vacío = todo.
    #[serde(skip)]
    pub view: [f32; 4],
    /// Rejilla de aldeas (celdas de 64 tiles) para buscar vecinas sin recorrerlas todas. No se guarda.
    #[serde(skip)]
    pub vgrid: Vec<Vec<u16>>,
    #[serde(skip)]
    pub vgrid_n: usize,
    #[serde(skip)]
    pub vgrid_tick: u32,
    #[serde(skip)]
    pub eco_attempts: u32,
    #[serde(skip)]
    pub road_bits_ver: u32,
    pub vil: Vec<VillageEx>,
    pub fin: Vec<KingdomFin>,
    pub fvil: Vec<VillageFin>,
    /// Agravios entre reinos: (quien los siente, contra quién, puntos, motivo). A 100 puntos hay guerra.
    pub grief: Vec<(u16, u16, f32, u8)>,
    /// Datos de cada guerra al empezar: (a, b, aldeas de a, aldeas de b).
    pub war_info: Vec<(u16, u16, u16, u16)>,
    /// Último tick en que se declaró una guerra y en que cayó la capital de cada reino.
    pub last_war: u32,
    pub cap_fell: Vec<u32>,
    pub camp: Vec<Campaign>,
    /// Precio mundial del oro y la plata (valor por unidad).
    pub metals: [f32; 2],
    /// Burbuja especulativa por bien (fracción sobre el precio normal) y si está inflándose.
    pub bubble: [f32; GOODS],
    pub bubble_up: [bool; GOODS],
    pub dev: Vec<KingdomDev>,
    pub vdev: Vec<VillageDev>,
    pub cultures: Vec<Culture>,
    pub covert: Vec<Covert>,
    pub chron: Vec<Chron>,
    pub climate: Climate,
    pub ruins: Vec<Ruin>,
    /// Radiación por tile (0 limpio, 255 inhabitable) y misiles en vuelo.
    pub fallout: Vec<u8>,
    pub fallout_on: bool,
    pub missiles: Vec<Missile>,
    pub sorties: Vec<Sortie>,
    pub fauna: Vec<Animal>,
    /// Reino que gobierna el jugador (None: juega como dios).
    pub player: Option<u16>,
    pub oil: Vec<Oil>,
    pub storm: Option<Storm>,
    /// Incendios forestales: (tile, hasta cuándo arde).
    pub fires: Vec<(u32, u32)>,
    /// Especies extinguidas (bit por especie) y animales abatidos de cada una.
    pub extinct: u8,
    pub hunted: [u32; 3],
    pub council_last: u32,
    pub goals_done: u32,
    /// Contaminación acumulada, calentamiento resultante (0 a 3), casillas de costa anegadas y bombas usadas en la partida.
    pub pollution: f32,
    pub warming: f32,
    pub sea_rise: u32,
    pub nukes_used: u32,
    pub nuclear_powers_seen: bool,
    pub last_flood: u32,
    /// Producción mundial de lujo del periodo y amenaza pirata (0 a 1).
    pub lux_world: [f32; 4],
    pub pirate_heat: f32,
    /// Guerras con nombre: (a, b, nombre).
    pub war_names: Vec<(u16, u16, String)>,
    /// Época actual y desde cuándo; mayor nivel de cada técnica alcanzado en el mundo.
    pub era: u8,
    pub era_since: u32,
    pub tech_best: [u8; TECHS],
    /// Epidemia en curso: tipo, gravedad, mortalidad, inicio y aldeas afectadas.
    pub epi_kind: u8,
    pub epi_sev: f32,
    pub epi_mort: f32,
    pub epi_since: u32,
    pub epi_hit: u32,
    /// Escenario: id, inicio y estado (0 en curso, 1 ganado, 2 perdido).
    pub scenario: (u8, u32, u8),
    pub links: Vec<RoadLink>,
    /// Rutas marítimas entre puertos (tiles de agua).
    pub seas: Vec<RoadLink>,
    #[serde(skip)]
    pub road_version: u32,
    #[serde(skip)]
    pub tiles_version: u32,
    #[serde(skip)]
    pub astar: AStar,
    #[serde(skip)]
    pub flows: Vec<Flow>,
    /// Campos de distancia nuevos que se pueden calcular en este tick.
    #[serde(skip)]
    pub flow_budget: u32,
    /// Precio medio de cada bien en el mundo (valor).
    /// Reino de cada humano y matriz de guerras (se recalculan con la rejilla de combate).
    #[serde(skip)]
    pub grid_k: Vec<u16>,
    #[serde(skip)]
    pub war_mat: Vec<bool>,
    #[serde(skip)]
    pub war_n: usize,
    #[serde(skip)]
    pub world_price: [f32; GOODS],
}

/// Barco de expedición: descubre un continente (kind 0) o lleva colonos a fundar una aldea (kind 1).
#[derive(Serialize, Deserialize, Clone)]
pub struct Expedition {
    pub k: u16,
    pub from: u16,
    pub fx: f32,
    pub fy: f32,
    pub tx: f32,
    pub ty: f32,
    pub start: u32,
    pub arrive: u32,
    pub kind: u8,
    pub cont: u8,
    pub settlers: u32,
    /// Ruta por mar (puntos en tiles) que sigue el barco.
    pub path: Vec<(u16, u16)>,
}

/// Personaje: tipo 0 héroe, 1 profeta, 2 sabio, 3 descubridor. `died` = 0 mientras vive.
#[derive(Serialize, Deserialize, Clone)]
pub struct Figure {
    pub name: String,
    pub kind: u8,
    pub k: u16,
    pub born: u32,
    pub life: u32,
    pub died: u32,
    pub bio: String,
    pub work: String,
}
