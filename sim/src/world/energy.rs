use super::extra::*;
use super::*;

/// Eventos de energía (kind 33): b = 0 crisis energética, 1 pozo nuevo, 2 pozo agotado, 3 inversión en renovables.
const EV_ENERGY: u32 = 33;
/// Motivo del aviso de conflicto: guerra por el petróleo.
pub(crate) const R_OIL: u8 = 26;

impl World {
    /// Cada 100 ticks: demanda y oferta de energía de cada reino (carbón, petróleo, renovables), crisis y guerras por pozos.
    pub(crate) fn energy_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        let nk = self.kingdoms.len();
        let w = self.w as usize;
        // Primeros pozos de petróleo, repartidos por la tierra firme.
        if self.extra.oil.is_empty() && self.tick > 20 {
            let want = (self.tiles.len() / 60_000).clamp(3, 90);
            for _ in 0..want * 40 {
                if self.extra.oil.len() >= want {
                    break;
                }
                let (x, y) = (self.rng.range(self.w) as u16, self.rng.range(self.h) as u16);
                if matches!(self.tiles[y as usize * w + x as usize], SAND | GRASS) {
                    let reserve = 300.0 + self.rng.f32() * 600.0;
                    self.extra.oil.push(Oil { x, y, reserve, owner: u16::MAX });
                }
            }
        }
        let mut oil_supply = vec![0f32; nk];
        let mut burned = 0.0f32;
        for i in 0..self.extra.oil.len() {
            let o = self.extra.oil[i].clone();
            let idx = o.y as usize * w + o.x as usize;
            let owner = match self.territory.get(idx) {
                Some(&t) if t > 0 => t - 1,
                _ => u16::MAX,
            };
            self.extra.oil[i].owner = owner;
            if owner == u16::MAX || o.reserve <= 0.0 {
                continue;
            }
            // Perforar exige metalurgia y artillería avanzadas.
            if self.tech_lvl(owner, 1) >= 3 && self.tech_lvl(owner, 3) >= 2 {
                let prod = o.reserve.min(2.0);
                self.extra.oil[i].reserve -= prod;
                oil_supply[owner as usize] += prod;
                burned += prod;
                if self.extra.oil[i].reserve <= 0.0 && self.kingdoms[owner as usize].pop >= 100 {
                    self.event(EV_ENERGY, owner as u32, 2);
                }
            }
        }
        self.extra.pollution += burned * 0.03;
        // Un pozo nuevo cuando escasean.
        let alive_wells = self.extra.oil.iter().filter(|o| o.reserve > 0.0).count();
        if alive_wells < 3 + self.tiles.len() / 400_000 && self.rng.f32() < 0.02 {
            let (x, y) = (self.rng.range(self.w) as u16, self.rng.range(self.h) as u16);
            if matches!(self.tiles[y as usize * w + x as usize], SAND | GRASS) {
                self.extra.oil.push(Oil { x, y, reserve: 300.0 + self.rng.f32() * 500.0, owner: u16::MAX });
                self.event(EV_ENERGY, x as u32 | (y as u32) << 16, 1);
            }
        }
        for k in 0..nk {
            if !self.kingdoms[k].alive {
                continue;
            }
            let (mut demand, mut coal) = (0.0f32, 0.0f32);
            for (i, v) in self.villages.iter().enumerate() {
                if !v.alive || v.kingdom as usize != k {
                    continue;
                }
                demand += v.pop as f32 * if v.age >= 1 { 0.0008 * (1.0 + 0.3 * v.age as f32) } else { 0.0003 };
                if self.tech_lvl(k as u16, 1) >= 1 {
                    coal += v.deposits[4].len() as f32 * 0.015;
                }
                let _ = i;
            }
            let renew = self.extra.dev[k].renew;
            let (cs, os, rs) = (coal, oil_supply[k] * 0.8, renew * 0.6);
            let supply = cs + os + rs;
            {
                let d = &mut self.extra.dev[k];
                d.energy = [cs, os, rs];
                d.e_demand = demand;
                d.e_supply = supply;
            }
            let in_crisis = self.extra.dev[k].crisis_until > now;
            if demand > 1.0 && supply < demand * 0.8 {
                if !in_crisis {
                    self.extra.dev[k].crisis_until = now + 1600;
                    if self.kingdoms[k].pop >= 100 {
                        self.event(EV_ENERGY, k as u32, 0);
                        let text = format!("Crisis energética en {}: la demanda supera a la oferta", self.kingdoms[k].name);
                        self.chron(6, text);
                    }
                }
                // Sin energía se mira con codicia el petróleo del vecino.
                let (kx, ky) = if self.kingdoms[k].capital != NONE { (self.villages[self.kingdoms[k].capital as usize].x, self.villages[self.kingdoms[k].capital as usize].y) } else { (0.0, 0.0) };
                let targets: Vec<u16> = self.extra.oil.iter().filter(|o| o.owner != u16::MAX && o.owner as usize != k && o.reserve > 0.0 && ((o.x as f32 - kx).powi(2) + (o.y as f32 - ky).powi(2)).sqrt() < 90.0).map(|o| o.owner).collect();
                for t in targets {
                    self.add_grief(k as u16, t, 4.0, R_OIL);
                }
            }
            // Renovables: se invierte cuando aprieta la crisis o el calentamiento.
            if self.tech_lvl(k as u16, 0) >= 3 && self.extra.kin[k].treasury > 100.0 && (self.extra.warming > 0.5 || in_crisis) && self.extra.dev[k].renew < 12.0 && self.rng.f32() < 0.15 {
                self.extra.dev[k].renew += 1.0;
                self.extra.kin[k].treasury -= 40.0;
                if self.kingdoms[k].pop >= 100 && self.rng.f32() < 0.3 {
                    self.event(EV_ENERGY, k as u32, 3);
                }
            }
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Energía de un reino: [demanda, oferta, carbón, petróleo, renovables, crisis (0/1)].
    pub fn kingdom_energy(&self, id: u32) -> Vec<f32> {
        match self.extra.dev.get(id as usize) {
            Some(d) => vec![d.e_demand, d.e_supply, d.energy[0], d.energy[1], d.energy[2], (d.crisis_until > self.tick as u32) as u32 as f32],
            None => Vec::new(),
        }
    }

    /// Pozos de petróleo: [x, y, reservas, reino que lo explota (-1 nadie)] por pozo.
    pub fn oil_info(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.extra.oil.len() * 4);
        for o in &self.extra.oil {
            out.extend_from_slice(&[o.x as f32, o.y as f32, o.reserve, if o.owner == u16::MAX { -1.0 } else { o.owner as f32 }]);
        }
        out
    }
}
