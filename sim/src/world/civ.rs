use super::extra::NO_CULT;
use super::*;

const EV_CONFLICT: u32 = 17;
const EV_SOC: u32 = 31;
/// Motivo del aviso de conflicto: 30 estalla una guerra civil.
pub(crate) const R_CIVIL: u8 = 30;
const REL_NAMES: [&str; 8] = ["la fe del Sol", "la fe del Río", "la fe de la Montaña", "la fe del Bosque", "la fe del Mar", "la fe del Fuego", "la fe de la Luna", "la fe de la Tierra"];

impl World {
    /// Cada 100 ticks: guerras civiles y contagio de religiones.
    pub(crate) fn civ_tick(&mut self) {
        self.ensure_extra();
        self.civil_war_check();
        self.religion_spread();
        // Las guerras civiles acabadas salen de la lista.
        self.extra.x2.civ.civil_wars.retain(|c| self.wars.iter().any(|w| (w.0 == c.0 && w.1 == c.1) || (w.0 == c.1 && w.1 == c.0)));
    }

    /// Un reino grande, descontento y sin legitimidad se parte en dos bandos: una guerra civil de verdad,
    /// con la mitad de sus pueblos del lado rebelde.
    fn civil_war_check(&mut self) {
        let now = self.tick as u32;
        for k in 0..self.kingdoms.len() {
            if !self.kingdoms[k].alive || self.kingdoms[k].villages < 8 || self.extra.x2.civ.civil_wars.iter().any(|c| c.0 as usize == k || c.1 as usize == k) {
                continue;
            }
            let legit = self.extra.kin[k].legit;
            let unhappy: f32 = {
                let vs: Vec<f32> = (0..self.villages.len()).filter(|&v| self.villages[v].alive && self.villages[v].kingdom as usize == k).map(|v| self.extra.vil[v].happiness).collect();
                vs.iter().sum::<f32>() / vs.len().max(1) as f32
            };
            if legit >= 25.0 || unhappy >= 45.0 || self.rng.f32() >= 0.006 {
                continue;
            }
            let cap = self.kingdoms[k].capital;
            // El foco de la rebelión: la aldea más descontenta que no sea la capital.
            let Some(r) = (0..self.villages.len())
                .filter(|&v| self.villages[v].alive && self.villages[v].kingdom as usize == k && v as u16 != cap)
                .min_by(|&a, &b| self.extra.vil[a].happiness.partial_cmp(&self.extra.vil[b].happiness).unwrap())
            else {
                continue;
            };
            let (rx, ry) = (self.villages[r].x, self.villages[r].y);
            let mut rebels: Vec<usize> = (0..self.villages.len())
                .filter(|&u| self.villages[u].alive && self.villages[u].kingdom as usize == k && u as u16 != cap && ((self.villages[u].x - rx).powi(2) + (self.villages[u].y - ry).powi(2)).sqrt() < 90.0 && (u == r || self.extra.vil[u].happiness < 60.0))
                .collect();
            if rebels.len() < 3 {
                continue;
            }
            let own = self.kingdoms[k].villages as usize;
            rebels.truncate((own * 6 / 10).max(3));
            let before = self.kingdoms.len();
            self.civil_secede(&rebels, k as u16);
            if self.kingdoms.len() > before {
                let nk = (self.kingdoms.len() - 1) as u16;
                self.extra.x2.civ.civil_wars.push((k as u16, nk, now));
                self.extra.x2.civ.revolutions += 1;
                // Los rebeldes proclaman otro régimen y la capital arde.
                self.extra.dev[nk as usize].regime = 1 - self.extra.dev[k].regime.min(1);
                if self.extra.dev[nk as usize].regime == 1 {
                    self.extra.dev[nk as usize].last_election = now;
                }
                let houses = self.villages[cap as usize].houses;
                for _ in 0..(houses / 6).min(12) {
                    self.damage_house(cap as usize);
                }
                let text = format!("Estalla la guerra civil en {}: {} se alza contra el gobierno", self.kingdoms[k].name, self.kingdoms[nk as usize].name);
                self.chron(7, text);
                self.event(EV_CONFLICT, nk as u32, R_CIVIL as u32 | (k as u32) << 8);
                self.event(EV_SOC, k as u32, 6);
            }
        }
    }

    /// Crea el reino rebelde con los pueblos dados y le declara la guerra civil al original.
    fn civil_secede(&mut self, rebels: &[usize], old: u16) {
        let nk = self.new_kingdom(Some(old));
        let center = rebels[0];
        self.kingdoms[nk as usize].capital = center as u16;
        let tick = self.tick as u32;
        for &u in rebels {
            self.villages[u].kingdom = nk;
            let ex = &mut self.extra.vil[u];
            ex.happiness = 62.0;
            ex.unrest = 0;
            ex.conquered = tick.max(1);
        }
        self.ensure_extra();
        let c = self.extra.vdev[center].culture;
        if c != NO_CULT {
            self.extra.dev[nk as usize].culture = c;
        }
        self.name_war(nk, old, 0);
        self.declare(nk, old);
        if let Some(n) = self.extra.war_names.iter_mut().find(|w| (w.0 == nk && w.1 == old) || (w.0 == old && w.1 == nk)) {
            n.2 = format!("Guerra civil de {}", self.kingdoms[old as usize].name);
        }
        self.update_kingdoms();
        self.rebuild_buffers();
    }

    /// Las fes se contagian por vecindad: una aldea pequeña rodeada de otra religión acaba adoptándola.
    fn religion_spread(&mut self) {
        let now = self.tick as u32;
        let phase = (self.tick / 100) as usize % 6;
        let n = self.villages.len();
        for v in 0..n {
            if v % 6 != phase || !self.villages[v].alive || self.villages[v].pop < 8 {
                continue;
            }
            let (vx, vy, vr) = (self.villages[v].x, self.villages[v].y, self.extra.vil[v].rel);
            // Presión de cada fe vecina: población cercana ponderada por distancia.
            let mut press = [0f32; 8];
            for u in 0..n {
                if u == v || !self.villages[u].alive {
                    continue;
                }
                let d2 = (self.villages[u].x - vx).powi(2) + (self.villages[u].y - vy).powi(2);
                if d2 > 28.0 * 28.0 {
                    continue;
                }
                let w = self.villages[u].pop as f32 / (4.0 + d2.sqrt());
                press[(self.extra.vil[u].rel as usize).min(7)] += w;
            }
            let own = press[(vr as usize).min(7)] + self.villages[v].pop as f32 * 0.25;
            let (best, bp) = press.iter().enumerate().fold((0usize, 0f32), |a, (i, &p)| if p > a.1 { (i, p) } else { a });
            if best as u8 != vr && bp > own * 1.6 && self.rng.f32() < 0.2 {
                self.extra.vil[v].rel = best as u8;
                // Si la mayoría de su reino ya la practica, pasa a ser la oficial.
                let k = self.villages[v].kingdom as usize;
                let mut cnt = [0u32; 8];
                let mut tot = 0;
                for u in 0..n {
                    if self.villages[u].alive && self.villages[u].kingdom as usize == k {
                        cnt[(self.extra.vil[u].rel as usize).min(7)] += 1;
                        tot += 1;
                    }
                }
                if tot >= 4 && cnt[best] * 2 > tot && self.extra.kin[k].religion as usize != best && now.wrapping_sub(self.extra.x2.civ.last_spread) > 600 {
                    self.extra.kin[k].religion = best as u8;
                    self.extra.x2.civ.last_spread = now.max(1);
                    let text = format!("{} adopta {} como religión oficial por contagio de sus vecinos", self.kingdoms[k].name, REL_NAMES[best]);
                    self.chron(2, text);
                }
            }
        }
    }
}
