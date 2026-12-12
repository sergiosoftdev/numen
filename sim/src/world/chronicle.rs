use super::extra::*;
use super::*;

const EV_SCENARIO: u32 = 21;
const EV_CLIMATE: u32 = 22;

pub(crate) const ERA_NAMES: [&str; 8] = ["Edad Antigua", "Edad del Hierro", "Edad Media", "Renacimiento", "Era de la Pólvora", "Era Moderna", "Era Atómica", "Era Espacial"];
const ERA_AT: [u32; 8] = [0, 5, 10, 15, 20, 26, 32, 38];
pub(crate) const CLIMATE_NAMES: [&str; 5] = ["Clima templado", "Gran sequía", "Pequeña edad de hielo", "Calentamiento", "Invierno volcánico"];
const SCENARIOS: [&str; 9] = ["Mundo libre", "Unifica el continente", "Sobrevive cien años", "Alcanza la pólvora", "Paz perpetua", "Imperio de la fe", "Guerra Fría", "Conquista espacial", "Planeta herido"];

impl World {
    /// Anota algo en la crónica del mundo. kind: 0 general, 1 técnica, 2 cultura, 3 intriga, 4 guerra, 5 paz, 6 desastre, 7 política, 8 época.
    pub(crate) fn chron(&mut self, kind: u8, text: String) {
        let tick = self.tick as u32;
        self.extra.chron.push(Chron { tick, kind, text });
        if self.extra.chron.len() > 700 {
            self.extra.chron.drain(0..100);
        }
    }

    /// Nombre de la guerra según su motivo, con numeral si ya hubo otras iguales.
    pub(crate) fn name_war(&mut self, a: u16, b: u16, reason: u8) {
        let base = match reason {
            1 => "Guerra del Embargo",
            2 => "Guerra de los Aranceles",
            3 => "Guerra del Atentado",
            4 => "Guerra de la Fe",
            5 => "Guerra de la Ambición",
            6 => "Guerra de la Deuda",
            _ => "Guerra Fronteriza",
        };
        let n = self.extra.war_names.iter().filter(|w| w.2.starts_with(base)).count() + self.extra.chron.iter().filter(|c| c.kind == 4 && c.text.contains(base)).count();
        let roman = ["", " II", " III", " IV", " V", " VI", " VII", " VIII", " IX", " X"];
        let name = format!("{base}{}", roman[n.min(9)]);
        let text = format!("Estalla la {name}: {} contra {}", self.kingdoms[a as usize].name, self.kingdoms[b as usize].name);
        self.extra.war_names.retain(|w| !((w.0 == a && w.1 == b) || (w.0 == b && w.1 == a)));
        self.extra.war_names.push((a, b, name));
        self.chron(4, text);
    }

    /// Una guerra acaba: queda en la crónica con su nombre.
    pub(crate) fn chron_war_end(&mut self, win: Option<(u16, u16)>, a: u16, b: u16, start: u32) {
        let years = (self.tick as u32).wrapping_sub(start) / YEAR;
        let name = self.extra.war_names.iter().find(|w| (w.0 == a && w.1 == b) || (w.0 == b && w.1 == a)).map(|w| w.2.clone()).unwrap_or_else(|| format!("Guerra de {} y {}", self.kingdoms[a as usize].name, self.kingdoms[b as usize].name));
        self.extra.war_names.retain(|w| !((w.0 == a && w.1 == b) || (w.0 == b && w.1 == a)));
        if name == "~" {
            return;
        }
        let yr = if years == 1 { "año" } else { "años" };
        let text = match win {
            Some((w, l)) => format!("Fin de la {name}: {} derrota a {} tras {years} {yr}", self.kingdoms[w as usize].name, self.kingdoms[l as usize].name),
            None => format!("Fin de la {name}: paz sin vencedor tras {years} {yr}"),
        };
        self.chron(5, text);
    }

    /// Época del mundo: sale de lo más avanzado que ha alcanzado algún reino en cada técnica.
    pub(crate) fn era_tick(&mut self) {
        let sum: u32 = self.extra.tech_best.iter().map(|&x| x as u32).sum();
        let era = ERA_AT.iter().rposition(|&t| sum >= t).unwrap_or(0) as u8;
        if era > self.extra.era {
            self.extra.era = era;
            self.extra.era_since = self.tick as u32;
            self.chron(8, format!("Comienza la {}", ERA_NAMES[era as usize]));
        }
    }

    /// Cuánto rinde la tierra por el clima de largo plazo.
    pub(crate) fn climate_mult(&self) -> f32 {
        [1.0, 0.75, 0.82, 1.06, 0.72][self.extra.climate.phase.min(4) as usize] * (1.0 - 0.07 * self.extra.warming)
    }

    /// Fases climáticas largas y erupciones.
    pub(crate) fn climate_tick(&mut self) {
        let now = self.tick as u32;
        if self.extra.climate.phase != 0 {
            if now >= self.extra.climate.until {
                let p = self.extra.climate.phase;
                self.extra.climate = Climate::default();
                self.event(EV_CLIMATE, p as u32, 0);
                self.chron(6, format!("Termina: {}", CLIMATE_NAMES[p as usize].to_lowercase()));
            }
        } else if self.rng.f32() < 0.0035 {
            let phase = 1 + self.rng.range(3) as u8;
            let dur = match phase {
                1 => 2400,
                2 => 4400,
                _ => 4000,
            };
            self.extra.climate = Climate { phase, until: now + dur + self.rng.range(1200) };
            self.event(EV_CLIMATE, phase as u32, 1);
            self.chron(6, format!("Comienza: {}", CLIMATE_NAMES[phase as usize].to_lowercase()));
        }
        // Una erupción cada varias décadas, en una montaña cualquiera.
        if self.tick % (YEAR as u64) == 300 && self.rng.f32() < 0.03 {
            let n = self.tiles.len() as u32;
            for _ in 0..300 {
                let idx = self.rng.range(n) as usize;
                if self.tiles[idx] == MOUNTAIN {
                    let (x, y) = ((idx as u32 % self.w) as f32 + 0.5, (idx as u32 / self.w) as f32 + 0.5);
                    self.erupt(x, y);
                    break;
                }
            }
        }
    }

    /// Un volcán revienta: lava que cambia el mapa, aldeas cercanas arrasadas y ceniza que enfría el mundo.
    pub(crate) fn erupt(&mut self, cx: f32, cy: f32) {
        self.ensure_extra();
        self.smite(cx, cy, 4.5);
        self.paint(cx, cy, 2.6, MOUNTAIN);
        self.extra.tiles_version += 1;
        let mut hit = 0;
        for v in 0..self.villages.len() {
            if !self.villages[v].alive {
                continue;
            }
            let d = ((self.villages[v].x - cx).powi(2) + (self.villages[v].y - cy).powi(2)).sqrt();
            if d < 16.0 {
                hit += 1;
                let f = 1.0 - d / 16.0;
                self.extra.vil[v].happiness = (self.extra.vil[v].happiness - 30.0 * f).max(0.0);
                self.villages[v].food *= 1.0 - 0.6 * f;
            }
        }
        let now = self.tick as u32;
        if self.extra.climate.phase == 0 {
            self.extra.climate = Climate { phase: 4, until: now + 2400 };
        }
        self.event(EV_CLIMATE, 4, 2 | (cx as u32) << 8 | (cy as u32) << 20);
        self.chron(6, format!("Erupción volcánica en ({}, {}): {hit} pueblos castigados y un invierno de ceniza", cx as u32, cy as u32));
    }

    /// Objetivos opcionales: comprueba el escenario activo.
    pub(crate) fn scenario_tick(&mut self) {
        let (id, start, state) = self.extra.scenario;
        if id == 0 || state != 0 {
            return;
        }
        let now = self.tick as u32;
        let alive: Vec<usize> = (0..self.villages.len()).filter(|&i| self.villages[i].alive).collect();
        let mut win = false;
        let mut lose = false;
        match id {
            1 => {
                let mut count = vec![0u32; self.kingdoms.len()];
                for &i in &alive {
                    count[self.villages[i].kingdom as usize] += 1;
                }
                let top = count.iter().copied().max().unwrap_or(0);
                win = alive.len() >= 8 && top as f32 >= alive.len() as f32 * 0.75;
            }
            2 => {
                win = now.wrapping_sub(start) >= 100 * YEAR && !alive.is_empty();
                lose = alive.is_empty();
            }
            3 => win = (0..self.kingdoms.len()).any(|k| self.kingdoms[k].alive && self.tech_lvl(k as u16, 3) >= 3),
            4 => {
                if !self.wars.is_empty() {
                    self.extra.scenario.1 = now;
                } else {
                    win = now.wrapping_sub(start) >= 30 * YEAR;
                }
            }
            5 => {
                let mut count = [0u32; 16];
                for &i in &alive {
                    let r = self.extra.vil[i].rel;
                    if r != 255 {
                        count[(r as usize).min(15)] += 1;
                    }
                }
                let top = count.iter().copied().max().unwrap_or(0);
                win = alive.len() >= 8 && top as f32 >= alive.len() as f32 * 0.7;
            }
            6 => {
                // Guerra Fría: al menos dos potencias nucleares y cuarenta años sin que estalle una sola bomba.
                lose = self.extra.nukes_used > 0;
                win = self.extra.nuclear_powers_seen && now.wrapping_sub(start) >= 40 * YEAR && !lose;
            }
            7 => {
                let total: f32 = self.extra.dev.iter().map(|d| d.sats.iter().sum::<f32>()).sum();
                win = total >= 8.0;
            }
            8 => {
                lose = self.extra.warming >= 2.0;
                win = now.wrapping_sub(start) >= 80 * YEAR && !lose;
            }
            _ => {}
        }
        if win || lose {
            self.extra.scenario.2 = if win { 1 } else { 2 };
            self.event(EV_SCENARIO, id as u32, win as u32);
            self.chron(0, format!("Escenario «{}»: {}", SCENARIOS[id as usize], if win { "cumplido" } else { "fracasado" }));
        }
    }

    fn scenario_progress(&self) -> f32 {
        let (id, start, _) = self.extra.scenario;
        let now = self.tick as u32;
        let alive: Vec<usize> = (0..self.villages.len()).filter(|&i| self.villages[i].alive).collect();
        let n = alive.len().max(1) as f32;
        match id {
            1 => {
                let mut count = vec![0u32; self.kingdoms.len()];
                for &i in &alive {
                    count[self.villages[i].kingdom as usize] += 1;
                }
                (count.iter().copied().max().unwrap_or(0) as f32 / n / 0.75).min(1.0)
            }
            2 => (now.wrapping_sub(start) as f32 / (100 * YEAR) as f32).min(1.0),
            3 => (0..self.kingdoms.len()).filter(|&k| self.kingdoms[k].alive).map(|k| self.tech_lvl(k as u16, 3) as f32 / 3.0).fold(0.0, f32::max).min(1.0),
            4 => (now.wrapping_sub(start) as f32 / (30 * YEAR) as f32).min(1.0),
            5 => {
                let mut count = [0u32; 16];
                for &i in &alive {
                    let r = self.extra.vil[i].rel;
                    if r != 255 {
                        count[(r as usize).min(15)] += 1;
                    }
                }
                (count.iter().copied().max().unwrap_or(0) as f32 / n / 0.7).min(1.0)
            }
            6 => {
                if self.extra.nukes_used > 0 {
                    0.0
                } else {
                    (now.wrapping_sub(start) as f32 / (40 * YEAR) as f32).min(1.0) * if self.extra.nuclear_powers_seen { 1.0 } else { 0.5 }
                }
            }
            7 => (self.extra.dev.iter().map(|d| d.sats.iter().sum::<f32>()).sum::<f32>() / 8.0).min(1.0),
            8 => (now.wrapping_sub(start) as f32 / (80 * YEAR) as f32).min(1.0),
            _ => 0.0,
        }
    }
}

#[wasm_bindgen]
impl World {
    pub fn chronicle_len(&self) -> u32 {
        self.extra.chron.len() as u32
    }

    /// "tick\tcategoría\ttexto" de la entrada i (0 = la más antigua).
    pub fn chronicle_at(&self, i: u32) -> String {
        self.extra.chron.get(i as usize).map_or(String::new(), |c| format!("{}\t{}\t{}", c.tick, c.kind, c.text))
    }

    /// Época actual: [índice, desde qué tick, suma de técnicas máximas].
    pub fn era_info(&self) -> Vec<f32> {
        vec![self.extra.era as f32, self.extra.era_since as f32, self.extra.tech_best.iter().map(|&x| x as f32).sum()]
    }

    pub fn era_name(&self, i: u32) -> String {
        ERA_NAMES.get(i as usize).map_or(String::new(), |s| s.to_string())
    }

    /// Clima: [fase, ticks que quedan].
    pub fn climate_info(&self) -> Vec<f32> {
        vec![self.extra.climate.phase as f32, self.extra.climate.until.saturating_sub(self.tick as u32) as f32]
    }

    pub fn climate_name(&self, i: u32) -> String {
        CLIMATE_NAMES.get(i as usize).map_or(String::new(), |s| s.to_string())
    }

    /// Fija el escenario (0 = mundo libre).
    pub fn set_scenario(&mut self, id: u32) {
        self.extra.scenario = (id.min(8) as u8, self.tick as u32, 0);
        self.extra.nukes_used = 0;
        self.extra.nuclear_powers_seen = false;
    }

    pub fn scenario_name(&self, i: u32) -> String {
        SCENARIOS.get(i as usize).map_or(String::new(), |s| s.to_string())
    }

    /// Escenario: [id, estado (0 en curso, 1 cumplido, 2 fracasado), progreso 0 a 1].
    pub fn scenario_info(&self) -> Vec<f32> {
        let (id, _, st) = self.extra.scenario;
        vec![id as f32, st as f32, if st == 1 { 1.0 } else { self.scenario_progress() }]
    }

    /// Poderes divinos nuevos: 1 profeta, 2 plaga, 3 volcán, 4 terremoto, 5 inspiración, 6 curación, 7 sequía, 8 cosecha, 9 paz. Devuelve si hubo efecto.
    pub fn divine(&mut self, power: u32, x: f32, y: f32) -> bool {
        self.ensure_extra();
        let near = self.nearest_village(x, y).filter(|n| n.1 <= 14.0 * 14.0).map(|n| n.0 as usize);
        match power {
            1 => {
                // El profeta convierte a la aldea y a las de alrededor; su reino adopta la fe.
                let Some(v) = near else { return false };
                let rel = (self.rng.range(8)) as u8;
                let k = self.villages[v].kingdom as usize;
                let (vx, vy) = (self.villages[v].x, self.villages[v].y);
                for u in 0..self.villages.len() {
                    let d = ((self.villages[u].x - vx).powi(2) + (self.villages[u].y - vy).powi(2)).sqrt();
                    if self.villages[u].alive && d < 40.0 {
                        self.extra.vil[u].rel = rel;
                        self.extra.vil[u].happiness = (self.extra.vil[u].happiness + 8.0).min(100.0);
                    }
                }
                self.extra.kin[k].religion = rel;
                self.extra.kin[k].legit = (self.extra.kin[k].legit + 15.0).min(100.0);
                self.chron(0, format!("Un profeta surge en {} y {} abraza una nueva fe", self.villages[v].name, self.kingdoms[k].name));
                true
            }
            2 => {
                let Some(v) = near else { return false };
                self.extra.vil[v].plague_until = 0;
                self.extra.vil[v].immune_until = 0;
                self.infect(v, 0);
                true
            }
            3 => {
                self.erupt(x, y);
                true
            }
            4 => {
                let Some(v) = near else { return false };
                self.earthquake(v);
                true
            }
            5 => {
                let Some(v) = near else { return false };
                let k = self.villages[v].kingdom as usize;
                let t = self.rng.range(TECHS as u32) as usize;
                self.extra.dev[k].tech[t] = (self.extra.dev[k].tech[t] + 0.7).min(5.0);
                self.chron(1, format!("Una inspiración divina ilumina a los sabios de {}", self.kingdoms[k].name));
                true
            }
            6 => {
                // Curación: la epidemia remite en la aldea y sus vecinas, que quedan inmunes un tiempo.
                let Some(v) = near else { return false };
                let (vx, vy) = (self.villages[v].x, self.villages[v].y);
                let tick = self.tick as u32;
                for u in 0..self.villages.len() {
                    let d = ((self.villages[u].x - vx).powi(2) + (self.villages[u].y - vy).powi(2)).sqrt();
                    if self.villages[u].alive && d < 25.0 {
                        self.extra.vil[u].plague_until = 0;
                        self.extra.vil[u].immune_until = tick + 8000;
                    }
                }
                true
            }
            7 => {
                self.drought = 800;
                self.rain_target = 0.08;
                self.event(10, 1, 0);
                true
            }
            8 => {
                let Some(v) = near else { return false };
                self.bumper_harvest(v);
                true
            }
            9 => {
                // Paz divina: acaban todas las guerras del reino de la aldea más cercana.
                let Some(v) = near else { return false };
                let k = self.villages[v].kingdom;
                let mut any = false;
                while let Some(idx) = self.wars.iter().position(|w| w.0 == k || w.1 == k) {
                    self.end_war(idx);
                    any = true;
                }
                any
            }
            10 => {
                self.nuke_at(x, y, NONE);
                true
            }
            11 => {
                self.air_strike_at(x, y);
                true
            }
            12 => {
                // Diluvio: los ríos se desbordan en todo el mundo.
                if self.extra.rivers.is_empty() {
                    return false;
                }
                self.start_flood();
                self.rain_target = 1.5;
                true
            }
            13 => {
                // Lluvia de fuego: bolas de fuego caen sobre la zona y prenden los edificios.
                let mut any = false;
                for _ in 0..14 {
                    let (a, r) = (self.rng.f32() * TAU, self.rng.f32().sqrt() * 9.0);
                    let (fx, fy) = (x + a.cos() * r, y + a.sin() * r);
                    if let Some((v, d2)) = self.nearest_village(fx, fy) {
                        if d2 < 100.0 {
                            self.damage_house(v as usize);
                            self.kill_humans(v as usize, 3, false);
                            any = true;
                        }
                    }
                    self.add_ruin(fx.clamp(1.0, self.w as f32 - 2.0) as u16, fy.clamp(1.0, self.h as f32 - 2.0) as u16, 3);
                    self.smite(fx, fy, 1.5);
                }
                any
            }
            14 => {
                // Escudo divino: la aldea se rodea de murallas y su gente recupera el ánimo.
                let Some(v) = near else { return false };
                self.extra.vdev[v].walls = 3;
                self.extra.vil[v].happiness = 100.0;
                self.villages[v].food = self.villages[v].capacity;
                self.chron(0, format!("Un escudo divino protege a {}", self.villages[v].name));
                true
            }
            15 => {
                // Maná: lluvia de alimento sobre todas las aldeas del reino más cercano.
                let Some(v) = near else { return false };
                let k = self.villages[v].kingdom;
                for u in 0..self.villages.len() {
                    if self.villages[u].alive && self.villages[u].kingdom == k {
                        self.villages[u].food = self.villages[u].capacity;
                        self.extra.vil[u].happiness = (self.extra.vil[u].happiness + 15.0).min(100.0);
                    }
                }
                self.chron(0, format!("Cae maná del cielo sobre {}", self.kingdoms[k as usize].name));
                true
            }
            _ => false,
        }
    }
}
