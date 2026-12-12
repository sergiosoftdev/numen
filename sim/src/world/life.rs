use super::*;

const EV_DISASTER: u32 = 15;

impl World {
    /// Cada 100 ticks: las crecidas de primavera de los ríos.
    pub(crate) fn life_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        let year_pos = self.tick % (SEASON_TICKS * 4);
        let year = (self.tick / (SEASON_TICKS * 4)) as u32;
        // Fin de la crecida: el agua se retira y deja la tierra más fértil.
        if self.extra.x2.life.flood_until != 0 && now >= self.extra.x2.life.flood_until {
            self.extra.x2.life.flood_until = 0;
            self.extra.tiles_version += 1;
            self.event(EV_DISASTER, 0, 13);
        }
        // Inicio: en las primeras semanas de la primavera, con el deshielo, algunos años los ríos se desbordan.
        if year_pos < 100 && self.extra.x2.life.flood_year != year + 1 && !self.extra.rivers.is_empty() {
            self.extra.x2.life.flood_year = year + 1;
            let p = if self.rain > 1.1 { 0.8 } else { 0.4 };
            if self.rng.f32() < p {
                self.start_flood();
            }
        }
    }

    pub(crate) fn start_flood(&mut self) {
        let now = self.tick as u32;
        self.extra.x2.life.flood_until = now + 500;
        self.extra.tiles_version += 1;
        let (w, h) = (self.w as i32, self.h as i32);
        // Los cultivos junto al cauce se pierden.
        for &r in &self.extra.rivers.clone() {
            let (rx, ry) = ((r % self.w) as i32, (r / self.w) as i32);
            for dy in -2..=2 {
                for dx in -2..=2 {
                    let (x, y) = (rx + dx, ry + dy);
                    if x >= 0 && y >= 0 && x < w && y < h {
                        let i = (y * w + x) as usize;
                        if self.field[i] != 0 {
                            self.field[i] = 0;
                        }
                    }
                }
            }
        }
        // Las aldeas ribereñas lo sufren: comida perdida, malestar y algún edificio dañado.
        let mut hit = 0;
        for v in 0..self.villages.len() {
            if !self.villages[v].alive {
                continue;
            }
            let (vx, vy) = (self.villages[v].x as i32, self.villages[v].y as i32);
            let mut near = false;
            'scan: for dy in -5..=5 {
                for dx in -5..=5 {
                    let (x, y) = (vx + dx, vy + dy);
                    if x >= 0 && y >= 0 && x < w && y < h && self.river[(y * w + x) as usize] != 0 {
                        near = true;
                        break 'scan;
                    }
                }
            }
            if near {
                self.villages[v].food *= 0.8;
                let hp = &mut self.extra.vil[v].happiness;
                *hp = (*hp - 6.0).max(0.0);
                if self.rng.f32() < 0.3 {
                    self.damage_house(v);
                }
                hit += 1;
            }
        }
        if hit > 0 {
            self.event(EV_DISASTER, 0, 12 | (hit.min(200) as u32) << 8);
            let text = format!("Las crecidas de primavera desbordan los ríos y anegan {hit} aldeas");
            self.chron(6, text);
        }
    }
}

#[wasm_bindgen]
impl World {
    pub fn flood_active(&self) -> bool {
        self.extra.x2.life.flood_until != 0
    }

    /// Tiles anegados por una crecida (a menos de 2 tiles de un río).
    pub fn flood_tiles(&self) -> Vec<u32> {
        if self.extra.x2.life.flood_until == 0 {
            return Vec::new();
        }
        let (w, h) = (self.w as i32, self.h as i32);
        let mut out = Vec::new();
        for &r in &self.extra.rivers {
            let (rx, ry) = ((r % self.w) as i32, (r / self.w) as i32);
            for dy in -2i32..=2 {
                for dx in -2i32..=2 {
                    let (x, y) = (rx + dx, ry + dy);
                    if dx * dx + dy * dy <= 5 && x >= 0 && y >= 0 && x < w && y < h {
                        let i = (y * w + x) as usize;
                        if !matches!(self.tiles[i], DEEP | WATER) {
                            out.push(i as u32);
                        }
                    }
                }
            }
        }
        out
    }
}
