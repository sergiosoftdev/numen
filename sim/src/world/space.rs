use super::extra::*;
use super::*;

/// Eventos del espacio (kind 30): b = 0 satélite lanzado (tipo << 8), 1 satélite derribado, 3 escudo antimisil;
/// el aviso de misil interceptado lleva el objetivo y el lanzador en `a` y el punto de la explosión en `b`.
const EV_SPACE: u32 = 30;
pub(crate) const SAT_NAMES: [&str; 3] = ["reconocimiento", "alerta temprana", "comunicaciones"];
pub(crate) const LM_SILO: u16 = 8;

impl World {
    /// Silos de misiles operativos de un reino.
    pub(crate) fn silos_of(&self, k: u16) -> usize {
        self.houses.chunks_exact(4).filter(|c| c[3] == LM_SILO && self.villages[c[2] as usize].alive && self.villages[c[2] as usize].kingdom == k).count()
    }

    pub(crate) fn sat_count(&self, k: u16, t: usize) -> f32 {
        self.extra.dev.get(k as usize).map_or(0.0, |d| d.sats[t])
    }

    /// Cada 100 ticks: lanzamientos, escudos, silos y guerra de satélites.
    pub(crate) fn space_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        let nk = self.kingdoms.len();
        let mut nuclear = 0;
        for k in 0..nk {
            if !self.kingdoms[k].alive {
                continue;
            }
            let sp = self.tech_lvl(k as u16, 7);
            let atom = self.tech_lvl(k as u16, 6);
            if self.extra.dev[k].nukes >= 1 {
                nuclear += 1;
            }
            // Los satélites envejecen y hay que reponerlos.
            for t in 0..3 {
                let s = &mut self.extra.dev[k].sats[t];
                *s *= 0.9985;
                if *s < 0.05 {
                    *s = 0.0;
                }
            }
            let total: f32 = self.extra.dev[k].sats.iter().sum();
            if sp >= 1 && total < 9.0 && self.extra.kin[k].treasury > 90.0 && now.wrapping_sub(self.extra.dev[k].last_sat) > 1500 && self.rng.f32() < 0.25 {
                let war = self.wars.iter().any(|w| w.0 as usize == k || w.1 as usize == k);
                // En guerra se prefiere comunicaciones y reconocimiento; en paz, alerta temprana.
                let t = if war { [0usize, 2, 0, 1][self.rng.range(4) as usize] } else { [0usize, 1, 2, 1][self.rng.range(4) as usize] };
                self.extra.dev[k].sats[t] += 1.0;
                self.extra.dev[k].last_sat = now.max(1);
                self.extra.kin[k].treasury -= 80.0;
                if total < 0.5 {
                    let text = format!("{} pone en órbita su primer satélite", self.kingdoms[k].name);
                    self.chron(1, text);
                }
                self.event(EV_SPACE, k as u32, (t as u32) << 8);
            }
            // Escudo antimisil: cúpula que intercepta un porcentaje de los misiles.
            if sp >= 2 && self.extra.dev[k].shield < 0.8 && self.extra.kin[k].treasury > 150.0 && now.wrapping_sub(self.extra.dev[k].last_shield) > 2500 && self.rng.f32() < 0.2 {
                self.extra.dev[k].shield += 0.1;
                self.extra.dev[k].last_shield = now.max(1);
                self.extra.kin[k].treasury -= 60.0;
                self.event(EV_SPACE, k as u32, 3);
            }
            // Silos: quien domina el átomo los levanta en sus ciudades.
            if atom >= 1 && self.silos_of(k as u16) < 2 && self.extra.kin[k].treasury > 60.0 && self.rng.f32() < 0.2 {
                let cap = self.kingdoms[k].capital;
                let site = (0..self.villages.len())
                    .filter(|&i| self.villages[i].alive && self.villages[i].kingdom as usize == k && self.villages[i].hall && self.villages[i].pop >= 40 && i as u16 != cap)
                    .max_by_key(|&i| self.villages[i].pop);
                if let Some(v) = site {
                    if self.place_landmark(v, LM_SILO) {
                        self.extra.kin[k].treasury -= 40.0;
                        let text = format!("{} construye un silo de misiles cerca de {}", self.kingdoms[k].name, self.villages[v].name);
                        self.chron(5, text);
                    }
                }
            }
        }
        if nuclear >= 2 {
            self.extra.nuclear_powers_seen = true;
        }
        // Guerra espacial: los antisatélites dejan ciego al rival.
        for (a, b, _) in self.wars.clone() {
            for (s, o) in [(a, b), (b, a)] {
                if !self.kingdoms[s as usize].alive || !self.kingdoms[o as usize].alive || self.tech_lvl(s, 7) < 3 {
                    continue;
                }
                let has: Vec<usize> = (0..3).filter(|&t| self.extra.dev[o as usize].sats[t] >= 1.0).collect();
                if has.is_empty() || self.rng.f32() >= 0.03 {
                    continue;
                }
                let t = has[self.rng.range(has.len() as u32) as usize];
                self.extra.dev[o as usize].sats[t] -= 1.0;
                self.add_infamy_pub(s as usize, 4.0);
                self.add_grief(o, s, 15.0, 3);
                self.event(EV_SPACE, s as u32, 1 | (t as u32) << 8 | (o as u32) << 16);
            }
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Espacio de un reino: [técnica espacial, satélites de reconocimiento, de alerta, de comunicaciones, escudo (0 a 1), silos, bombas].
    pub fn kingdom_space(&self, id: u32) -> Vec<f32> {
        let k = id as u16;
        let Some(d) = self.extra.dev.get(id as usize) else { return Vec::new() };
        vec![self.tech_lvl(k, 7) as f32, d.sats[0], d.sats[1], d.sats[2], d.shield, self.silos_of(k) as f32, d.nukes as f32]
    }

    /// Satélites de todo el mundo: [reino, tipo (0 a 2), índice] por satélite, para dibujar las órbitas.
    pub fn satellites_info(&self) -> Vec<f32> {
        let mut out = Vec::new();
        for (k, d) in self.extra.dev.iter().enumerate() {
            if !self.kingdoms.get(k).map_or(false, |x| x.alive) {
                continue;
            }
            for t in 0..3 {
                for i in 0..(d.sats[t].round() as u32) {
                    out.extend_from_slice(&[k as f32, t as f32, i as f32]);
                }
            }
        }
        out
    }
}
