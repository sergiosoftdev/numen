use super::extra::*;
use super::*;

const EV_CLIMATE: u32 = 22;

impl World {
    fn land_ok(&self, x: f32, y: f32) -> bool {
        tile_walkable(&self.tiles, self.w, self.h, x, y) && !self.building[y as usize * self.w as usize + x as usize]
    }

    /// Cada 100 ticks: fauna salvaje, caza y pesca, contaminación y subida del nivel del mar.
    pub(crate) fn nature_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        let (w, h) = (self.w as f32, self.h as f32);
        let cap = (self.tiles.len() / 5000).clamp(40, 900);
        // Movimiento: paseos al azar por terreno válido.
        for i in 0..self.extra.fauna.len() {
            let a = self.extra.fauna[i].clone();
            let dir = a.dir + (self.rng.f32() - 0.5) * 1.4;
            let step = 0.5 + self.rng.f32() * 1.2 * if a.kind == 3 { 3.0 } else { 1.0 };
            let (nx, ny) = ((a.x + dir.cos() * step).clamp(1.0, w - 2.0), (a.y + dir.sin() * step).clamp(1.0, h - 2.0));
            let idx = ny as usize * self.w as usize + nx as usize;
            let ok = match a.kind {
                3 => true,
                4 => matches!(self.tiles[idx], WATER),
                _ => self.land_ok(nx, ny) && !self.irradiated(idx),
            };
            let an = &mut self.extra.fauna[i];
            if ok {
                an.x = nx;
                an.y = ny;
            }
            an.dir = dir;
        }
        // Radiación y construcciones: los animales de tierra huyen o mueren donde hay radiación.
        if self.extra.fallout_on {
            let wu = self.w as usize;
            let rad: Vec<bool> = self.extra.fauna.iter().map(|a| a.kind != 3 && self.irradiated(a.y as usize * wu + a.x as usize)).collect();
            let mut k = 0;
            self.extra.fauna.retain(|_| {
                let keep = !rad[k];
                k += 1;
                keep
            });
        }
        // Nacimientos: cerca de otros de su especie o en un sitio nuevo.
        let mut spawned = 0;
        while self.extra.fauna.len() < cap && spawned < 14 {
            spawned += 1;
            let kind = [0u8, 0, 0, 1, 2, 2, 3, 4, 4][self.rng.range(9) as usize];
            if kind < 3 && self.extra.extinct & (1 << kind) != 0 {
                continue;
            }
            let (mut x, mut y) = (self.rng.f32() * w, self.rng.f32() * h);
            if !self.extra.fauna.is_empty() && self.rng.f32() < 0.6 {
                let o = self.extra.fauna[self.rng.range(self.extra.fauna.len() as u32) as usize].clone();
                if o.kind == kind {
                    x = (o.x + (self.rng.f32() - 0.5) * 6.0).clamp(1.0, w - 2.0);
                    y = (o.y + (self.rng.f32() - 0.5) * 6.0).clamp(1.0, h - 2.0);
                }
            }
            let idx = y as usize * self.w as usize + x as usize;
            let t = self.tiles[idx];
            let ok = match kind {
                3 => matches!(t, GRASS | FOREST),
                4 => t == WATER,
                1 => t == FOREST,
                _ => matches!(t, GRASS | FOREST) && self.land_ok(x, y),
            };
            if ok {
                self.extra.fauna.push(Animal { x, y, kind, dir: self.rng.f32() * TAU });
            }
        }
        // Caza: los aldeanos abaten animales cercanos y se llevan comida; se agota si cazan de más.
        let vcount = self.villages.len();
        if vcount > 0 {
            let draws = (self.extra.fauna.len() / 8).min(120);
            for _ in 0..draws {
                let fi = self.rng.range(self.extra.fauna.len().max(1) as u32) as usize;
                let Some(a) = self.extra.fauna.get(fi).cloned() else { break };
                if a.kind > 2 {
                    continue;
                }
                if let Some((v, d2)) = self.nearest_village(a.x, a.y) {
                    let v = v as usize;
                    if d2 < 81.0 && self.villages[v].alive && self.villages[v].pop >= 8 && self.extra.vdev[v].game > 3.0 {
                        let cap_food = self.villages[v].capacity * 3.0 + 20.0;
                        self.villages[v].food = (self.villages[v].food + 4.0).min(cap_food);
                        self.extra.vdev[v].game = (self.extra.vdev[v].game - 1.5).max(0.0);
                        self.extra.hunted[a.kind as usize] += 1;
                        self.extra.fauna.swap_remove(fi);
                    }
                }
            }
        }
        // Extinciones: una especie cazada sin freno desaparece del mundo para siempre.
        for kind in 0..3u8 {
            if self.extra.extinct & (1 << kind) == 0 && self.extra.hunted[kind as usize] >= 20 && !self.extra.fauna.iter().any(|a| a.kind == kind) {
                self.extra.extinct |= 1 << kind;
                let name = ["el ciervo", "el lobo", "el jabalí"][kind as usize];
                self.chron(6, format!("Se extingue {name} tras años de caza sin control"));
            }
        }
        // Reservas: la caza se recupera con tiempo; la pesca da comida a los puertos y se agota si se abusa.
        for v in 0..vcount {
            if !self.villages[v].alive {
                continue;
            }
            let g = &mut self.extra.vdev[v].game;
            *g = (*g + 0.35).min(100.0);
            if self.extra.vil[v].dock != u32::MAX && self.villages[v].pop >= 20 {
                let before = self.extra.vdev[v].fish;
                let catch = (1.0 + self.villages[v].pop as f32 * 0.012).min(before);
                self.extra.vdev[v].fish = (before - catch * 0.8 + 1.1).clamp(0.0, 100.0);
                let cap_food = self.villages[v].capacity * 3.0 + 20.0;
                self.villages[v].food = (self.villages[v].food + catch * 0.9).min(cap_food);
                if before >= 8.0 && self.extra.vdev[v].fish < 8.0 && self.villages[v].pop >= 60 {
                    let text = format!("Colapso pesquero en {}: la sobrepesca vacía el mar", self.villages[v].name);
                    self.chron(6, text);
                }
            } else {
                let f = &mut self.extra.vdev[v].fish;
                *f = (*f + 0.8).min(100.0);
            }
        }
        self.climate_change(now);
    }

    /// Contaminación de la industria, las guerras y la radiación: calienta el mundo y sube el nivel del mar.
    fn climate_change(&mut self, now: u32) {
        let mut industry = 0.0f32;
        for v in &self.villages {
            if v.alive && v.age >= 2 {
                industry += v.pop as f32 * 0.00004 * v.age as f32;
            }
        }
        industry += self.wars.len() as f32 * 0.02;
        if self.extra.fallout_on {
            industry += 0.05;
        }
        let before = self.extra.warming;
        self.extra.pollution = self.extra.pollution * 0.9993 + industry;
        self.extra.warming = ((self.extra.pollution - 6.0) / 10.0).clamp(0.0, 3.0);
        for lvl in [1.0f32, 2.0] {
            if before < lvl && self.extra.warming >= lvl {
                self.chron(6, format!("El calentamiento global alcanza el nivel {}: se derriten los hielos y suben los mares", lvl as u32));
            }
        }
        if self.extra.warming >= 1.0 && self.extra.climate.phase == 0 && self.rng.f32() < 0.02 {
            self.extra.climate = Climate { phase: 3, until: now + 5000 };
            self.event(EV_CLIMATE, 3, 1);
        }
        // Nivel del mar: la costa baja se inunda poco a poco.
        if self.extra.warming >= 1.1 && now.wrapping_sub(self.extra.last_flood) > 400 {
            self.extra.last_flood = now.max(1);
            let mut flooded = 0u32;
            let want = (self.extra.warming * 8.0) as u32;
            let (wi, hi) = (self.w as i32, self.h as i32);
            for _ in 0..800 {
                if flooded >= want {
                    break;
                }
                let (x, y) = (self.rng.range(self.w) as i32, self.rng.range(self.h) as i32);
                let idx = (y * wi + x) as usize;
                if !matches!(self.tiles[idx], SAND | GRASS) {
                    continue;
                }
                let coastal = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| {
                    let (nx, ny) = (x + dx, y + dy);
                    nx >= 0 && ny >= 0 && nx < wi && ny < hi && matches!(self.tiles[(ny * wi + nx) as usize], WATER | DEEP)
                });
                if coastal {
                    self.tiles[idx] = WATER;
                    self.res_kind[idx] = R_NONE;
                    self.res_amt[idx] = 0;
                    self.res_max[idx] = 0;
                    self.field[idx] = 0;
                    if idx < self.extra.road.len() {
                        self.extra.road[idx] = 0;
                    }
                    flooded += 1;
                }
            }
            if flooded > 0 {
                let before_rise = self.extra.sea_rise;
                self.extra.sea_rise += flooded;
                self.extra.tiles_version += 1;
                self.extra.road_version += 1;
                self.extra.flows.clear();
                self.purge_houses();
                if before_rise / 100 != self.extra.sea_rise / 100 {
                    let text = format!("El mar ha anegado ya {} casillas de costa", self.extra.sea_rise);
                    self.chron(6, text);
                }
            }
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Animales visibles: [x, y, especie (0 ciervo, 1 lobo, 2 jabalí, 3 ave, 4 peces), rumbo] por animal.
    pub fn fauna_info(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.extra.fauna.len() * 4);
        for a in &self.extra.fauna {
            out.extend_from_slice(&[a.x, a.y, a.kind as f32, a.dir]);
        }
        out
    }

    /// Clima del mundo: [contaminación, calentamiento (0 a 3), casillas de costa anegadas, bombas usadas].
    pub fn climate_change_info(&self) -> Vec<f32> {
        vec![self.extra.pollution, self.extra.warming, self.extra.sea_rise as f32, self.extra.nukes_used as f32]
    }

    /// Puertos: [aldea, x, y, reino, bloqueado (0/1), reserva de pesca] por puerto.
    pub fn ports_info(&self) -> Vec<f32> {
        let now = self.tick as u32;
        let mut out = Vec::new();
        for (i, v) in self.villages.iter().enumerate() {
            if !v.alive || self.extra.vil.get(i).map_or(true, |e| e.dock == u32::MAX) {
                continue;
            }
            let blocked = self.extra.dev.get(v.kingdom as usize).map_or(false, |d| d.blockade_until > now);
            out.extend_from_slice(&[i as f32, v.x, v.y, v.kingdom as f32, blocked as u32 as f32, self.extra.vdev.get(i).map_or(0.0, |d| d.fish)]);
        }
        out
    }
}
