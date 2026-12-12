//! Estado nuevo en secciones independientes. Cada sección se guarda con su nombre y su propio formato:
//! si cambia la forma de una, solo esa vuelve a empezar; las demás (y el resto de la partida) se conservan.
//! Para añadir una función nueva: crear una sección aquí (o añadir campos a una que aún no se haya publicado),
//! sin tocar `Extra` ni subir `EXTRA_VER`.
use serde::{Deserialize, Serialize};

/// Hitos del espacio: quién llegó primero a la Luna y a Marte, y cuándo.
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct SpaceExt {
    pub moon_first: Option<u16>,
    pub moon_tick: u32,
    pub mars_first: Option<u16>,
    pub mars_tick: u32,
}

/// Asedio de una aldea: quién la cerca, desde cuándo y última vez que había sitiadores.
#[derive(Serialize, Deserialize, Clone)]
pub struct Siege {
    pub v: u16,
    pub by: u16,
    pub start: u32,
    pub last: u32,
}

/// Guerra de verdad: asedios, retiradas ordenadas y refuerzos.
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct War3Ext {
    pub sieges: Vec<Siege>,
    /// Reinos que se repliegan (reino, hasta cuándo).
    pub retreat: Vec<(u16, u32)>,
    pub last_front_msg: u32,
}

/// Mundo vivo: crecidas de los ríos, cosechas y obras nuevas en las ciudades.
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct LifeExt {
    pub flood_until: u32,
    pub flood_year: u32,
    pub harvest_year: u32,
}

/// Sociedad: guerras civiles activas y contagio de religiones.
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct CivExt {
    /// (reino original, reino rebelde, tick de inicio)
    pub civil_wars: Vec<(u16, u16, u32)>,
    pub last_spread: u32,
    pub revolutions: u32,
}

/// Misión opcional del jugador-dios: estado 0 activa, 1 cumplida, 2 fallida.
#[derive(Serialize, Deserialize, Clone)]
pub struct Quest {
    pub kind: u8,
    pub a: u16,
    pub b: u16,
    pub start: u32,
    pub deadline: u32,
    pub state: u8,
    pub reward: u32,
    pub hold: u32,
    pub text: String,
}

#[derive(Default, Serialize, Deserialize, Clone)]
pub struct QuestExt {
    pub quests: Vec<Quest>,
    pub last_gen: u32,
    pub done: u32,
    pub failed: u32,
}

#[derive(Default, Clone)]
pub struct Ext2 {
    pub space: SpaceExt,
    pub war3: War3Ext,
    pub life: LifeExt,
    pub civ: CivExt,
    pub quest: QuestExt,
}

fn put<T: Serialize>(out: &mut Vec<(String, Vec<u8>)>, name: &str, v: &T) {
    if let Ok(b) = bincode::serialize(v) {
        out.push((name.to_string(), b));
    }
}

impl Ext2 {
    pub fn encode(&self) -> Vec<u8> {
        let mut secs: Vec<(String, Vec<u8>)> = Vec::new();
        put(&mut secs, "space", &self.space);
        put(&mut secs, "war3", &self.war3);
        put(&mut secs, "life", &self.life);
        put(&mut secs, "civ", &self.civ);
        put(&mut secs, "quest", &self.quest);
        bincode::serialize(&secs).unwrap_or_default()
    }

    /// Lee las secciones que reconoce; las desconocidas, ausentes o dañadas se quedan como nuevas.
    pub fn decode(bytes: &[u8]) -> Ext2 {
        let mut x = Ext2::default();
        let secs: Vec<(String, Vec<u8>)> = bincode::deserialize(bytes).unwrap_or_default();
        for (name, b) in secs {
            match name.as_str() {
                "space" => {
                    if let Ok(v) = bincode::deserialize(&b) {
                        x.space = v;
                    }
                }
                "war3" => {
                    if let Ok(v) = bincode::deserialize(&b) {
                        x.war3 = v;
                    }
                }
                "life" => {
                    if let Ok(v) = bincode::deserialize(&b) {
                        x.life = v;
                    }
                }
                "civ" => {
                    if let Ok(v) = bincode::deserialize(&b) {
                        x.civ = v;
                    }
                }
                "quest" => {
                    if let Ok(v) = bincode::deserialize(&b) {
                        x.quest = v;
                    }
                }
                _ => {}
            }
        }
        x
    }
}
