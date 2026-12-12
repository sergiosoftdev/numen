use super::extra::*;
use super::*;

impl World {
    /// Un pueblo de costa con ayuntamiento y madera construye un puerto en la orilla.
    fn build_port(&mut self, v: usize) -> bool {
        let (cx, cy) = (self.villages[v].x as i32, self.villages[v].y as i32);
        let w = self.w as i32;
        let h = self.h as i32;
        for _ in 0..40 {
            let (x, y) = (cx + self.rng.range(19) as i32 - 9, cy + self.rng.range(19) as i32 - 9);
            if !self.footprint_free(x, y, 2, false) {
                continue;
            }
            // Alguna casilla de la parcela debe tocar agua; ese tile de agua será el atraque.
            let mut dock = None;
            'f: for dy in 0..2 {
                for dx in 0..2 {
                    for (nx, ny) in [(x + dx - 1, y + dy), (x + dx + 1, y + dy), (x + dx, y + dy - 1), (x + dx, y + dy + 1)] {
                        if nx < 0 || ny < 0 || nx >= w || ny >= h {
                            continue;
                        }
                        let ni = (ny * w + nx) as usize;
                        if matches!(self.tiles[ni], DEEP | WATER) {
                            dock = Some(ni);
                            break 'f;
                        }
                    }
                }
            }
            let Some(dock) = dock else { continue };
            self.place_building(v, x, y, 2);
            self.ensure_extra();
            self.extra.vil[v].dock = dock as u32;
            self.villages[v].stock[0] -= 6;
            return true;
        }
        false
    }

    /// Puertos nuevos y rutas marítimas entre puertos de reinos que no estén en guerra.
    pub(crate) fn sea_tick(&mut self) {
        self.ensure_extra();
        let n = self.villages.len();
        let phase = (self.tick / ECO_PERIOD) as usize % 10;
        self.extra.seas.retain(|l| self.villages[l.a as usize].alive && self.villages[l.b as usize].alive);

        for v in 0..n {
            if v % 10 != phase {
                continue;
            }
            let vil = &self.villages[v];
            if !vil.alive || !vil.hall || vil.pop < 40 || self.extra.vil[v].dock != u32::MAX || vil.stock[0] < 6 {
                continue;
            }
            // Solo si hay mar cerca.
            let w = self.w as i32;
            let (cx, cy) = (vil.x as i32, vil.y as i32);
            let near_sea = (-9..=9).step_by(3).any(|dy| {
                (-9..=9).step_by(3).any(|dx| {
                    let (x, y) = (cx + dx, cy + dy);
                    x >= 0 && y >= 0 && x < w && y < self.h as i32 && matches!(self.tiles[(y * w + x) as usize], DEEP | WATER)
                })
            });
            if near_sea && self.rng.f32() < 0.25 {
                self.build_port(v);
            }
        }

        // Rutas: cada puerto busca el puerto más cercano sin ruta, de cualquier reino salvo enemigos.
        let mut budget = 1;
        for v in 0..n {
            if v % 10 != phase || budget == 0 {
                continue;
            }
            self.extra.vil[v].sea_wait = self.extra.vil[v].sea_wait.saturating_sub(1);
            let dock = self.extra.vil[v].dock;
            if dock == u32::MAX || !self.villages[v].alive || self.extra.vil[v].sea_wait > 0 {
                continue;
            }
            if self.extra.seas.iter().filter(|l| l.a as usize == v || l.b as usize == v).count() >= 2 {
                continue;
            }
            let (vx, vy, k) = (self.villages[v].x, self.villages[v].y, self.villages[v].kingdom);
            let mut best: Option<(usize, f32)> = None;
            for u in 0..n {
                if u == v || !self.villages[u].alive || self.extra.vil[u].dock == u32::MAX {
                    continue;
                }
                if self.extra.seas.iter().any(|l| (l.a as usize == v && l.b as usize == u) || (l.a as usize == u && l.b as usize == v)) {
                    continue;
                }
                let ku = self.villages[u].kingdom;
                if ku != k && self.at_war(k, ku) {
                    continue;
                }
                let d = ((self.villages[u].x - vx).powi(2) + (self.villages[u].y - vy).powi(2)).sqrt();
                if d > 18.0 && d < 170.0 + 30.0 * self.tech_lvl(k, 2) as f32 && best.map_or(true, |(_, b)| d < b) {
                    best = Some((u, d));
                }
            }
            let Some((u, _)) = best else {
                self.extra.vil[v].sea_wait = 15;
                continue;
            };
            budget -= 1;
            match self.astar_path(dock as usize, self.extra.vil[u].dock as usize, 60_000, true) {
                Some(path) if path.len() < 420 + 60 * self.tech_lvl(k, 2) as usize => {
                    let len = path.len() as u32;
                    self.extra.seas.push(RoadLink { a: v as u16, b: u as u16, path, built: len, traffic: 0.0 });
                }
                _ => self.extra.vil[v].sea_wait = 40,
            }
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Rutas marítimas: [puerto a, puerto b, longitud, tráfico] por ruta.
    pub fn sea_links_info(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.extra.seas.len() * 4);
        for l in &self.extra.seas {
            out.extend_from_slice(&[l.a as f32, l.b as f32, l.path.len() as f32, l.traffic]);
        }
        out
    }

    pub fn sea_path(&self, i: u32) -> Vec<u32> {
        self.extra.seas.get(i as usize).map(|l| l.path.clone()).unwrap_or_default()
    }

    pub fn port_count(&self) -> u32 {
        self.extra.vil.iter().enumerate().filter(|(i, e)| e.dock != u32::MAX && self.villages.get(*i).map_or(false, |v| v.alive)).count() as u32
    }
}
