use super::extra::*;
use super::*;

const EV_LEADER: u32 = 14;
const EV_CONFLICT: u32 = 17;
/// Motivo nuevo del aviso de conflicto: cisma religioso.
pub(crate) const R_SCHISM: u8 = 25;

impl World {
    /// Reparto social de una aldea: (nobles, clero, mercaderes), el resto son campesinos. Crece con la edad,
    /// la riqueza y la fe del reino; las ciudades grandes tienen más de todo lo que no es campo.
    pub(crate) fn classes_of(&self, v: usize) -> (f32, f32, f32) {
        let vil = &self.villages[v];
        let age = vil.age as f32;
        let wealth = self.extra.vil.get(v).map_or(0.0, |e| e.wealth).max(0.0);
        let city = if vil.level >= 2 { 1.0 } else { 0.0 };
        let nobles = (0.008 + 0.012 * age + (wealth / (wealth + 400.0)) * 0.03).min(0.08);
        let clergy = (0.012 + 0.006 * age + 0.012 * city).min(0.06);
        let merchants = (0.01 + 0.012 * age + 0.03 * city + if self.extra.vil.get(v).map_or(false, |e| e.dock != u32::MAX) { 0.02 } else { 0.0 }).min(0.12);
        (nobles, clergy, merchants)
    }

    /// Cada 100 ticks: dinastías, migraciones y cismas religiosos.
    pub(crate) fn society_tick(&mut self) {
        self.ensure_extra();
        let tick = self.tick as u32;
        for k in 0..self.kingdoms.len() {
            if !self.kingdoms[k].alive {
                continue;
            }
            // Dinastía: la casa lleva el nombre del primer gobernante que se registra.
            if self.extra.dev[k].dynasty.is_empty() && !self.extra.kin[k].leader.is_empty() {
                let leader = self.extra.kin[k].leader.clone();
                self.extra.dev[k].dynasty = format!("Casa de {leader}");
            }
            // Heredero: se designa cuando el gobernante ya ha vivido un tercio de su vida.
            let e = &self.extra.kin[k];
            let lived = tick.wrapping_sub(e.leader_born);
            if self.extra.dev[k].heir.is_empty() && !e.leader.is_empty() && lived > e.leader_life / 3 {
                let seed = self.rng.next_u64() as u32;
                let female = self.rng.f32() < 0.5;
                // Hereda el rasgo del gobernante la mitad de las veces.
                let tr = if self.rng.f32() < 0.5 { self.extra.kin[k].leader_trait } else { self.rng.range(6) as u8 };
                let d = &mut self.extra.dev[k];
                d.heir = crate::names::person(seed, female);
                d.heir_trait = tr;
                d.heir_female = female;
            }
        }
        self.migrate_tick();
        self.schism_tick();
    }

    /// Cuando un gobernante muere o cae, el heredero toma el trono si lo hay. Devuelve (nombre, rasgo, mujer).
    pub(crate) fn take_heir(&mut self, k: usize) -> Option<(String, u8, bool)> {
        let d = self.extra.dev.get_mut(k)?;
        if d.heir.is_empty() || d.regime == 1 {
            return None;
        }
        Some((std::mem::take(&mut d.heir), d.heir_trait, d.heir_female))
    }

    /// Anota al gobernante saliente en la genealogía de la dinastía.
    pub(crate) fn record_reign(&mut self, k: usize) {
        let tick = self.tick as u32;
        let e = &self.extra.kin[k];
        if e.leader.is_empty() || k >= self.extra.dev.len() {
            return;
        }
        let line = format!("{} ({}–{})", e.leader, e.leader_since / YEAR + 1, tick / YEAR + 1);
        let d = &mut self.extra.dev[k];
        d.lineage.push(line);
        if d.lineage.len() > 10 {
            d.lineage.remove(0);
        }
    }

    /// La gente huye del hambre y del descontento hacia aldeas cercanas con comida y sitio.
    fn migrate_tick(&mut self) {
        let n = self.villages.len();
        let phase = (self.tick / 100) as usize % 3;
        for v in 0..n {
            if v % 3 != phase {
                continue;
            }
            let vil = &self.villages[v];
            // Una zona radiactiva se vacía: sus habitantes huyen aunque haya paz y comida.
            let rad = self.extra.fallout_on && self.irradiated(vil.y as usize * self.w as usize + vil.x as usize);
            if !vil.alive || vil.pop < 12 || !(rad || vil.starving || self.extra.vil[v].happiness < 22.0) {
                continue;
            }
            let (vx, vy, pop) = (vil.x, vil.y, vil.pop);
            // Destino: la aldea cercana con más comida y espacio.
            let mut best: Option<(usize, f32)> = None;
            for u in 0..n {
                let o = &self.villages[u];
                if u == v || !o.alive || o.starving || (o.pop as f32) > o.capacity * 0.9 {
                    continue;
                }
                let d = ((o.x - vx).powi(2) + (o.y - vy).powi(2)).sqrt();
                if d > if rad { 90.0 } else { 45.0 } || self.at_war(vil_kingdom(&self.villages, v), o.kingdom) || (rad && self.irradiated(o.y as usize * self.w as usize + o.x as usize)) {
                    continue;
                }
                let score = (o.capacity - o.pop as f32) / (10.0 + d);
                if best.map_or(true, |(_, s)| score > s) {
                    best = Some((u, score));
                }
            }
            let Some((u, _)) = best else { continue };
            let movers = ((pop as f32) * if rad { 0.3 } else { 0.06 }).ceil().clamp(2.0, if rad { 120.0 } else { 40.0 }) as u32;
            let (tx, ty) = (self.villages[u].x, self.villages[u].y);
            let mut moved = 0;
            for i in 0..self.home.len() {
                if moved >= movers {
                    break;
                }
                if self.home[i] as usize == v && self.job[i] != 4 {
                    let j = self.job[i] as usize;
                    if j > 0 {
                        let o = &mut self.villages[v];
                        o.jobs[j - 1] = o.jobs[j - 1].saturating_sub(1);
                    }
                    self.job[i] = 0;
                    self.task[i] = u32::MAX;
                    self.work[i] = 0;
                    self.hp[i] = 8;
                    self.tvil[i] = NONE;
                    self.home[i] = u as u16;
                    self.target[2 * i] = tx;
                    self.target[2 * i + 1] = ty;
                    self.wait[i] = 0;
                    moved += 1;
                }
            }
            self.villages[v].pop = self.villages[v].pop.saturating_sub(moved);
            self.villages[u].pop += moved;
            if rad {
                self.refugee_event(v, moved);
            }
            self.villages[u].peak_pop = self.villages[u].peak_pop.max(self.villages[u].pop);
        }
    }

    /// Cisma: una provincia descontenta de un reino grande rompe con la fe oficial y funda una iglesia y un reino propios.
    fn schism_tick(&mut self) {
        for k in 0..self.kingdoms.len() {
            if !self.kingdoms[k].alive || self.kingdoms[k].villages < 6 {
                continue;
            }
            let e = &self.extra.kin[k];
            let p = 0.00025 * (1.3 - e.legit / 100.0).clamp(0.2, 1.3);
            if self.rng.f32() >= p {
                continue;
            }
            let cap = self.kingdoms[k].capital;
            let mut best: Option<(usize, f32)> = None;
            for v in 0..self.villages.len() {
                let vil = &self.villages[v];
                if !vil.alive || vil.kingdom as usize != k || v as u16 == cap || vil.jobs[3] >= 8 {
                    continue;
                }
                let h = self.extra.vil[v].happiness;
                if h < 55.0 && best.map_or(true, |(_, s)| 70.0 - h > s) {
                    best = Some((v, 70.0 - h));
                }
            }
            let Some((v, _)) = best else { continue };
            let old_rel = self.extra.kin[k].religion;
            let new_rel = (old_rel + 1 + self.rng.range(7) as u8) % 8;
            let before = self.kingdoms.len();
            self.secede(v);
            if self.kingdoms.len() > before {
                let nk = self.kingdoms.len() - 1;
                self.ensure_extra();
                self.extra.kin[nk].religion = new_rel;
                for u in 0..self.villages.len() {
                    if self.villages[u].alive && self.villages[u].kingdom as usize == nk {
                        self.extra.vil[u].rel = new_rel;
                    }
                }
                self.event(EV_CONFLICT, nk as u32, R_SCHISM as u32 | (k as u32) << 8);
                let text = format!("Cisma religioso: {} rompe con la fe de {}", self.kingdoms[nk].name, self.kingdoms[k].name);
                self.chron(7, text);
            }
            return;
        }
    }

    /// Nombres de los gobernantes anteriores, del más viejo al más reciente.
    pub(crate) fn dynasty_lines(&self, k: usize) -> Vec<String> {
        self.extra.dev.get(k).map(|d| d.lineage.clone()).unwrap_or_default()
    }

    /// Cuántas bibliotecas (universidades) tiene un reino.
    pub(crate) fn libraries_of(&self, k: u16) -> usize {
        self.houses.chunks_exact(4).filter(|c| c[3] == 7 && self.villages[c[2] as usize].alive && self.villages[c[2] as usize].kingdom == k).count()
    }
}

fn vil_kingdom(v: &[Village], i: usize) -> u16 {
    v[i].kingdom
}

#[wasm_bindgen]
impl World {
    /// Dinastía: nombre de la casa, heredero (vacío si no hay) y rasgo, y si es mujer.
    pub fn kingdom_dynasty(&self, id: u32) -> String {
        match self.extra.dev.get(id as usize) {
            Some(d) => format!("{}\t{}\t{}\t{}", d.dynasty, d.heir, d.heir_trait, d.heir_female as u8),
            None => String::new(),
        }
    }

    /// Gobernantes anteriores separados por saltos de línea.
    pub fn kingdom_lineage(&self, id: u32) -> String {
        self.dynasty_lines(id as usize).join("\n")
    }

    /// Clases de una aldea: [nobles, clero, mercaderes, campesinos] como fracciones.
    pub fn village_classes(&self, id: u32) -> Vec<f32> {
        let v = id as usize;
        if v >= self.villages.len() {
            return Vec::new();
        }
        let (n, c, m) = self.classes_of(v);
        vec![n, c, m, (1.0 - n - c - m).max(0.0)]
    }

    pub fn kingdom_universities(&self, id: u32) -> u32 {
        self.libraries_of(id as u16) as u32
    }
}
