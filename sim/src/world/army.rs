use super::extra::*;
use super::*;

const EV_CONFLICT: u32 = 17;
/// Motivos nuevos del aviso de conflicto: 22 un general toma el mando, 23 un general cae, 24 ejército sin suministros.
pub(crate) const R_GENERAL: u8 = 22;
pub(crate) const R_GENERAL_FALL: u8 = 23;
pub(crate) const R_STARVING_ARMY: u8 = 24;

pub(crate) const UNIT_NAMES: [&str; 5] = ["Infantería", "Arqueros", "Caballería", "Artillería", "Blindados"];
pub(crate) const GENERAL_TRAITS: [&str; 4] = ["Audaz", "Cauto", "Estratega", "Carismático"];

/// Daño relativo de cada arma contra cada otra (fila: atacante; columna: defensor).
/// La infantería con picas frena a la caballería, la caballería arrasa arqueros y artillería, los arqueros
/// castigan a la infantería y la artillería destroza todo lo que se le acerca poco a poco.
const MATCHUP: [[f32; 5]; 5] = [
    [1.0, 1.15, 1.3, 1.4, 0.5],
    [1.25, 1.0, 0.8, 1.1, 0.35],
    [0.7, 1.4, 1.0, 1.5, 0.4],
    [1.9, 1.6, 1.6, 1.0, 2.2],
    [3.2, 3.0, 3.4, 2.4, 1.6],
];
/// Alcance de cada arma en tiles.
const RANGE: [f32; 5] = [1.7, 4.0, 1.9, 6.0, 3.2];

impl World {
    /// Un edificio de la aldea prende fuego (bomba, cañonazo): arde un rato antes de derrumbarse.
    pub(crate) fn damage_house(&mut self, v: usize) {
        let now = self.tick as u32;
        let cand = self.houses.chunks_exact(4).rev().find(|c| c[2] as usize == v && c[3] == 0 && !self.extra.burning.iter().any(|b| b.0 == c[0] && b.1 == c[1])).map(|c| (c[0], c[1]));
        match cand {
            Some((x, y)) => {
                self.extra.burning.push((x, y, v as u16, now));
                if self.extra.burning.len() > 1500 {
                    self.extra.burning.remove(0);
                }
            }
            None => self.demolish_in_war(v),
        }
    }

    /// Los edificios en llamas se derrumban pasado un tiempo y dejan escombros.
    pub(crate) fn burning_tick(&mut self) {
        let now = self.tick as u32;
        let mut i = 0;
        while i < self.extra.burning.len() {
            let (x, y, v, t0) = self.extra.burning[i];
            if now.wrapping_sub(t0) < 500 + (x as u32 * 7 + y as u32 * 13) % 400 {
                i += 1;
                continue;
            }
            self.extra.burning.swap_remove(i);
            if let Some(idx) = self.houses.chunks_exact(4).position(|c| c[0] == x && c[1] == y && c[3] == 0) {
                let w = self.w as usize;
                for dy in 0..2 {
                    for dx in 0..2 {
                        self.building[(y as usize + dy) * w + x as usize + dx] = false;
                    }
                }
                self.houses.drain(idx * 4..idx * 4 + 4);
                self.villages[v as usize].houses = self.villages[v as usize].houses.saturating_sub(1);
                self.add_ruin(x.saturating_add(1), y.saturating_add(1), 2);
                // Mueren los que estaban dentro cuando el edificio se hunde entre las llamas.
                let vil = &self.villages[v as usize];
                let inside = ((vil.pop as f32 / vil.houses.max(1) as f32) * 0.45).ceil() as u32;
                self.kill_humans(v as usize, inside.min(vil.pop), false);
            }
        }
    }

    /// Derriba un edificio por la guerra (artillería, tanques, asalto) y deja escombros humeantes en su sitio.
    pub(crate) fn demolish_in_war(&mut self, v: usize) {
        let w = self.w as usize;
        let spot = self.houses.chunks_exact(4).rev().find(|c| c[2] as usize == v && c[3] == 0).map(|c| (c[0], c[1]));
        self.demolish_house(v);
        if let Some((x, y)) = spot {
            let _ = w;
            self.add_ruin(x.saturating_add(1), y.saturating_add(1), 2);
        }
    }

    /// Marca una ruina (0), un campo de batalla con cementerio (1), escombros de un edificio derribado (2) o un cráter de bomba (3).
    pub(crate) fn add_ruin(&mut self, x: u16, y: u16, kind: u8) {
        let tick = self.tick as u32;
        self.extra.ruins.push(Ruin { x, y, kind, tick });
        if self.extra.ruins.len() > 2500 {
            self.extra.ruins.remove(0);
        }
    }

    /// Arma del soldado i: estable (sale de su nacimiento) y limitada por la técnica del reino.
    pub(crate) fn unit_of(&self, i: usize, kingdom: u16) -> u8 {
        let h = (self.born[i] ^ (i as u32).wrapping_mul(2654435761)) % 100;
        let metal = self.tech_lvl(kingdom, 1);
        let gun = self.tech_lvl(kingdom, 3);
        // Blindados: hace falta artillería y acero avanzados.
        if gun >= 3 && metal >= 3 && h < if gun >= 4 { 24 } else { 13 } {
            4
        } else if gun >= 1 && h < 8 {
            3
        } else if metal >= 1 && (8..24).contains(&h) {
            2
        } else if (24..48).contains(&h) {
            1
        } else {
            0
        }
    }

    pub(crate) fn unit_range(unit: u8) -> f32 {
        RANGE[unit.min(4) as usize]
    }

    /// Multiplicador de daño: arma contra arma, general al mando y suministros del ejército.
    pub(crate) fn combat_mult(&self, att_unit: u8, def_unit: u8, kingdom: u16) -> f32 {
        let mut m = MATCHUP[att_unit.min(4) as usize][def_unit.min(4) as usize];
        if let Some(d) = self.extra.dev.get(kingdom as usize) {
            if !d.general.is_empty() {
                m *= match d.gen_trait {
                    0 => 1.12,
                    2 => 1.06,
                    3 => 1.04,
                    _ => 1.0,
                };
            }
            if d.supply < 25.0 {
                m *= 0.8;
            }
        }
        m
    }

    /// Cada 100 ticks: nombra generales, gasta y repone suministros y cuenta la fuerza de cada arma.
    pub(crate) fn army_tick(&mut self) {
        self.ensure_extra();
        self.burning_tick();
        let now = self.tick as u32;
        for k in 0..self.kingdoms.len() {
            if !self.kingdoms[k].alive {
                continue;
            }
            let war = self.wars.iter().any(|w| w.0 as usize == k || w.1 as usize == k);
            let soldiers = self.soldiers_of(k as u16) as f32;
            // Suministros: la guerra los consume según el ejército; el reino los repone con comida y tesoro.
            let rich = self.extra.kin[k].treasury > 0.0;
            let agri = self.tech_lvl(k as u16, 0) as f32;
            let d = &mut self.extra.dev[k];
            let comms = d.sats[2].min(4.0);
            if war {
                d.supply = (d.supply - soldiers * 0.0045 + 1.6 + agri * 0.25 + comms * 0.8 + if rich { 0.6 } else { 0.0 }).clamp(0.0, 100.0);
                if comms > 0.0 {
                    if let Some(c) = self.extra.camp.get_mut(k) {
                        c.morale = (c.morale + comms * 0.6).min(100.0);
                    }
                }
            } else {
                d.supply = (d.supply + 4.0).min(100.0);
            }
            let hungry = war && d.supply < 20.0;
            if hungry {
                if let Some(c) = self.extra.camp.get_mut(k) {
                    c.morale = (c.morale - 3.0).max(0.0);
                }
                if now.wrapping_sub(self.extra.camp[k].last_msg) > 2500 {
                    self.extra.camp[k].last_msg = now;
                    let foe = self.wars.iter().find_map(|w| if w.0 as usize == k { Some(w.1) } else if w.1 as usize == k { Some(w.0) } else { None }).unwrap_or(0);
                    self.event(EV_CONFLICT, k as u32, R_STARVING_ARMY as u32 | (foe as u32) << 8);
                }
            }
            // General: se nombra al empezar la guerra; se retira o cae con el tiempo.
            if war && self.extra.dev[k].general.is_empty() {
                let seed = self.rng.next_u64() as u32;
                let tr = self.rng.range(4) as u8;
                let name = crate::names::person(seed, false);
                let d = &mut self.extra.dev[k];
                d.general = name;
                d.gen_trait = tr;
                d.gen_wins = 0;
                d.gen_since = now.max(1);
                self.event(EV_CONFLICT, k as u32, R_GENERAL as u32 | (tr as u32) << 8);
            } else if !self.extra.dev[k].general.is_empty() && !war && now.wrapping_sub(self.extra.dev[k].gen_since) > 8000 && self.rng.f32() < 0.05 {
                self.extra.dev[k].general.clear();
            }
        }
    }

    /// Una victoria suma al general del vencedor; una derrota grande puede costarle la vida al del vencido.
    pub(crate) fn general_battle(&mut self, v: usize, old: u16, by: u16, was_capital: bool) {
        if let Some(d) = self.extra.dev.get_mut(by as usize) {
            if !d.general.is_empty() {
                d.gen_wins = d.gen_wins.saturating_add(1);
                if d.gen_trait == 3 {
                    if let Some(c) = self.extra.camp.get_mut(by as usize) {
                        c.morale = (c.morale + 5.0).min(100.0);
                    }
                }
                let text = format!("El general {} de {} toma {}", d.general, self.kingdoms[by as usize].name, self.villages[v].name);
                if was_capital || d.gen_wins % 5 == 0 {
                    self.chron(4, text);
                }
            }
        }
        let falls = if was_capital { 0.5 } else { 0.08 };
        if self.extra.dev.get(old as usize).map_or(false, |d| !d.general.is_empty()) && self.rng.f32() < falls {
            let name = std::mem::take(&mut self.extra.dev[old as usize].general);
            self.event(EV_CONFLICT, old as u32, R_GENERAL_FALL as u32);
            let text = format!("El general {name} de {} cae en la defensa de {}", self.kingdoms[old as usize].name, self.villages[v].name);
            self.chron(4, text);
        }
    }

    /// Soldados de un reino por arma: infantería, arqueros, caballería y artillería.
    pub(crate) fn army_composition(&self, k: u16) -> [u32; 5] {
        let mut out = [0u32; 5];
        for i in 0..self.job.len() {
            if self.job[i] == 4 {
                let v = self.home[i];
                if v != NONE && self.villages[v as usize].kingdom == k {
                    out[self.unit_of(i, k) as usize] += 1;
                }
            }
        }
        out
    }
}

#[wasm_bindgen]
impl World {
    /// Ejército de un reino: [infantería, arqueros, caballería, artillería, suministros, rasgo del general (-1 sin general), victorias].
    pub fn kingdom_army(&self, id: u32) -> Vec<f32> {
        let k = id as u16;
        let Some(d) = self.extra.dev.get(id as usize) else { return Vec::new() };
        let c = self.army_composition(k);
        vec![c[0] as f32, c[1] as f32, c[2] as f32, c[3] as f32, d.supply, if d.general.is_empty() { -1.0 } else { d.gen_trait as f32 }, d.gen_wins as f32, c[4] as f32]
    }

    pub fn kingdom_general(&self, id: u32) -> String {
        self.extra.dev.get(id as usize).map_or(String::new(), |d| d.general.clone())
    }

    /// Arma de un humano (0 infantería, 1 arqueros, 2 caballería, 3 artillería); 255 si no es soldado.
    pub fn unit_of_human(&self, i: u32) -> u32 {
        let i = i as usize;
        if i >= self.job.len() || self.job[i] != 4 || self.home[i] == NONE {
            return 255;
        }
        self.unit_of(i, self.villages[self.home[i] as usize].kingdom) as u32
    }
}

#[wasm_bindgen]
impl World {
    /// Edificios en llamas: [x, y, antigüedad en ticks] cada uno.
    pub fn burning_info(&self) -> Vec<f32> {
        let now = self.tick as u32;
        let mut out = Vec::with_capacity(self.extra.burning.len() * 3);
        for b in &self.extra.burning {
            out.extend_from_slice(&[b.0 as f32, b.1 as f32, now.wrapping_sub(b.3) as f32]);
        }
        out
    }

    /// Ruinas y campos de batalla: [x, y, tipo, antigüedad en ticks] por cada una.
    pub fn ruins_info(&self) -> Vec<f32> {
        let now = self.tick as u32;
        let mut out = Vec::with_capacity(self.extra.ruins.len() * 4);
        for r in &self.extra.ruins {
            out.extend_from_slice(&[r.x as f32, r.y as f32, r.kind as f32, now.wrapping_sub(r.tick) as f32]);
        }
        out
    }
}
