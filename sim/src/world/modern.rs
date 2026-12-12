use super::extra::*;
use super::*;

const EV_DISASTER: u32 = 15;
const EV_SOC: u32 = 31;
pub(crate) const DOGMA_NAMES: [&str; 8] = ["Pacifista", "Cruzada", "Comercial", "Ascética", "Ilustrada", "Tradicional", "Misionera", "Fatalista"];

impl World {
    /// Dogma de la religión oficial de un reino: da pequeñas ventajas y vicios.
    pub(crate) fn dogma_of(&self, k: u16) -> u8 {
        self.extra.kin.get(k as usize).map_or(0, |e| e.religion % 8)
    }

    /// Cada 100 ticks: huracanes, incendios forestales, gabinete y conspiraciones.
    pub(crate) fn modern_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        self.storm_tick(now);
        self.wildfire_tick(now);
        self.cabinet_tick(now);
    }

    /// Un huracán se forma en el mar, avanza hacia la costa y arrasa lo que encuentra.
    fn storm_tick(&mut self, now: u32) {
        let season = self.season();
        match self.extra.storm.clone() {
            None => {
                if (season == 1 || season == 2) && self.rng.f32() < 0.012 {
                    let cands: Vec<usize> = (0..self.villages.len()).filter(|&i| self.villages[i].alive && self.villages[i].pop >= 30).collect();
                    if cands.is_empty() {
                        return;
                    }
                    let t = cands[self.rng.range(cands.len() as u32) as usize];
                    let (tx, ty) = (self.villages[t].x, self.villages[t].y);
                    for _ in 0..40 {
                        let a = self.rng.f32() * TAU;
                        let r = 50.0 + self.rng.f32() * 40.0;
                        let (sx, sy) = (tx + a.cos() * r, ty + a.sin() * r);
                        if sx < 2.0 || sy < 2.0 || sx >= self.w as f32 - 2.0 || sy >= self.h as f32 - 2.0 {
                            continue;
                        }
                        if matches!(self.tiles[sy as usize * self.w as usize + sx as usize], WATER | DEEP) {
                            let d = ((tx - sx).powi(2) + (ty - sy).powi(2)).sqrt().max(1.0);
                            let speed = 2.2;
                            self.extra.storm = Some(Storm { x: sx, y: sy, vx: (tx - sx) / d * speed, vy: (ty - sy) / d * speed, power: 0.6 + self.rng.f32() * 0.9, until: now + 6000 });
                            self.event(EV_DISASTER, t as u32, 11);
                            let text = format!("Se forma un huracán en el mar rumbo a {}", self.villages[t].name);
                            self.chron(6, text);
                            break;
                        }
                    }
                }
            }
            Some(mut s) => {
                s.x += s.vx;
                s.y += s.vy;
                let out = s.x < 1.0 || s.y < 1.0 || s.x >= self.w as f32 - 1.0 || s.y >= self.h as f32 - 1.0;
                if out || now >= s.until || s.power < 0.12 {
                    self.extra.storm = None;
                    return;
                }
                let over_land = !matches!(self.tiles[s.y as usize * self.w as usize + s.x as usize], WATER | DEEP);
                if over_land {
                    s.power *= 0.93;
                }
                for v in 0..self.villages.len() {
                    if !self.villages[v].alive {
                        continue;
                    }
                    let d = ((self.villages[v].x - s.x).powi(2) + (self.villages[v].y - s.y).powi(2)).sqrt();
                    if d > 8.0 {
                        continue;
                    }
                    let strength = s.power * (1.0 - d / 8.0);
                    let houses = self.villages[v].houses;
                    for _ in 0..((houses as f32 * 0.05 * strength).ceil() as u32).min(6) {
                        self.demolish_in_war(v);
                    }
                    let pop = self.villages[v].pop;
                    self.kill_humans(v, ((pop as f32) * 0.01 * strength).ceil() as u32, false);
                    self.villages[v].food *= 1.0 - 0.3 * strength;
                    let h = &mut self.extra.vil[v].happiness;
                    *h = (*h - 8.0 * strength).max(0.0);
                    if strength > 0.25 && self.rng.f32() < 0.25 {
                        self.event(EV_DISASTER, v as u32, 9);
                    }
                }
                self.extra.storm = Some(s);
            }
        }
    }

    /// Incendios en verano seco: arden los bosques, se extienden y amenazan a las aldeas.
    fn wildfire_tick(&mut self, now: u32) {
        let w = self.w as usize;
        let summer = self.season() == 1;
        if summer && (self.drought > 0 || self.rain < 0.6) && self.extra.fires.len() < 150 && self.rng.f32() < 0.06 {
            for _ in 0..60 {
                let idx = self.rng.range(self.tiles.len() as u32) as usize;
                if self.tiles[idx] == FOREST && !self.extra.fires.iter().any(|f| f.0 as usize == idx) {
                    self.extra.fires.push((idx as u32, now + 600));
                    break;
                }
            }
        }
        let rainy = self.rain > 1.0;
        let mut spread: Vec<u32> = Vec::new();
        let mut burnt = false;
        let fires = std::mem::take(&mut self.extra.fires);
        let mut keep: Vec<(u32, u32)> = Vec::with_capacity(fires.len());
        for (idx, until) in fires {
            if now >= until || (rainy && self.rng.f32() < 0.5) {
                let i = idx as usize;
                if self.tiles[i] == FOREST {
                    self.tiles[i] = SAND;
                    self.res_kind[i] = R_NONE;
                    self.res_amt[i] = 0;
                    self.res_max[i] = 0;
                    burnt = true;
                }
                continue;
            }
            if self.rng.f32() < 0.18 {
                let (x, y) = ((idx as usize % w) as i32, (idx as usize / w) as i32);
                let (dx, dy) = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)][self.rng.range(6) as usize];
                let (nx, ny) = (x + dx, y + dy);
                if nx >= 0 && ny >= 0 && nx < self.w as i32 && ny < self.h as i32 {
                    spread.push((ny as usize * w + nx as usize) as u32);
                }
            }
            keep.push((idx, until));
        }
        for n in spread {
            if self.tiles[n as usize] == FOREST && keep.len() < 200 && !keep.iter().any(|f| f.0 == n) {
                keep.push((n, now + 600));
            }
        }
        // Las aldeas cercanas a un incendio sufren.
        for &(idx, _) in keep.iter().take(3) {
            let (fx, fy) = ((idx as usize % w) as f32, (idx as usize / w) as f32);
            if let Some((v, d2)) = self.nearest_village(fx, fy) {
                let v = v as usize;
                if d2 < 25.0 && self.villages[v].alive && self.rng.f32() < 0.3 {
                    self.demolish_in_war(v);
                    let pop = self.villages[v].pop;
                    self.kill_humans(v, (pop as f32 * 0.01).ceil() as u32, false);
                    if self.rng.f32() < 0.2 {
                        self.event(EV_DISASTER, v as u32, 10);
                    }
                }
            }
        }
        self.extra.fires = keep;
        if burnt {
            self.extra.tiles_version += 1;
        }
    }

    /// Gabinete de ministros: su lealtad sigue a la del gobernante; los desleales conspiran.
    fn cabinet_tick(&mut self, now: u32) {
        for k in 0..self.kingdoms.len() {
            if !self.kingdoms[k].alive || self.extra.kin[k].leader.is_empty() || self.kingdoms[k].pop < 60 {
                continue;
            }
            if self.extra.dev[k].cabinet.is_empty() {
                for role in ["Ministro de Guerra", "Ministro de Hacienda", "Canciller"] {
                    let seed = self.rng.next_u64() as u32;
                    let female = self.rng.f32() < 0.5;
                    let loyalty = 0.45 + self.rng.f32() * 0.4;
                    self.extra.dev[k].cabinet.push((role.to_string(), crate::names::person(seed, female), loyalty));
                }
            }
            let legit = self.extra.kin[k].legit / 100.0;
            let tyrant = self.extra.kin[k].leader_trait == 4;
            for i in 0..self.extra.dev[k].cabinet.len() {
                let noise = (self.rng.f32() - 0.5) * 0.08;
                let l = &mut self.extra.dev[k].cabinet[i].2;
                *l = (*l + (legit - *l) * 0.05 + noise - if tyrant { 0.01 } else { 0.0 }).clamp(0.0, 1.0);
            }
            let worst = (0..self.extra.dev[k].cabinet.len()).min_by(|&a, &b| self.extra.dev[k].cabinet[a].2.total_cmp(&self.extra.dev[k].cabinet[b].2));
            let Some(wi) = worst else { continue };
            if self.extra.dev[k].cabinet[wi].2 >= 0.22 || now.wrapping_sub(self.extra.dev[k].last_plot) < 6000 || self.rng.f32() >= 0.02 {
                continue;
            }
            self.extra.dev[k].last_plot = now.max(1);
            let (role, minister, _) = self.extra.dev[k].cabinet[wi].clone();
            let leader = self.extra.kin[k].leader.clone();
            if self.rng.f32() < 0.6 {
                // Asesinato: el gobernante muere y la sucesión se complica.
                self.extra.kin[k].leader_life = 0;
                let e = &mut self.extra.kin[k];
                e.uprising = (e.uprising + 15.0).min(99.0);
                self.event(EV_SOC, k as u32, 4);
                let text = format!("{leader} es asesinado en {}: la conjura la dirigía su {}", self.kingdoms[k].name, role.to_lowercase());
                self.chron(7, text);
            } else {
                // Golpe de Estado: el ministro se hace con el poder.
                self.record_reign(k);
                let tr = if self.rng.f32() < 0.5 { 0 } else { 4 };
                let e = &mut self.extra.kin[k];
                e.leader = minister.clone();
                e.leader_trait = tr;
                e.leader_since = now;
                e.leader_born = now.wrapping_sub(4000);
                e.leader_life = 14_000;
                e.reigns += 1;
                e.legit = 38.0;
                self.extra.dev[k].cabinet.clear();
                self.extra.dev[k].heir.clear();
                self.event(EV_SOC, k as u32, 5);
                let text = format!("Golpe de Estado en {}: {minister} derroca a {leader}", self.kingdoms[k].name);
                self.chron(7, text);
            }
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Gabinete de un reino: líneas "cargo\tnombre\tlealtad".
    pub fn kingdom_cabinet(&self, id: u32) -> String {
        self.extra.dev.get(id as usize).map_or(String::new(), |d| d.cabinet.iter().map(|(r, n, l)| format!("{r}\t{n}\t{l:.2}")).collect::<Vec<_>>().join("\n"))
    }

    /// Semilla con la que se generó el mundo (para compartirla).
    pub fn world_seed(&self) -> u32 {
        self.seed
    }

    pub fn dogma_name(&self, rel: u32) -> String {
        DOGMA_NAMES.get((rel % 8) as usize).map_or(String::new(), |s| s.to_string())
    }

    /// Huracán activo: [x, y, fuerza, activo (0/1)].
    pub fn storm_info(&self) -> Vec<f32> {
        match &self.extra.storm {
            Some(s) => vec![s.x, s.y, s.power, 1.0],
            None => vec![0.0, 0.0, 0.0, 0.0],
        }
    }

    /// Incendios forestales: [x, y] por casilla en llamas.
    pub fn fires_info(&self) -> Vec<f32> {
        let w = self.w as usize;
        self.extra.fires.iter().flat_map(|f| [(f.0 as usize % w) as f32, (f.0 as usize / w) as f32]).collect()
    }
}
