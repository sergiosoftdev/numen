use super::*;

pub(crate) const LM_COLISEUM: u16 = 3;
pub(crate) const LM_TEMPLE: u16 = 4;
pub(crate) const LM_STATUE: u16 = 5;
pub(crate) const LM_FOUNTAIN: u16 = 6;
pub(crate) const LM_LIBRARY: u16 = 7;
pub(crate) const LM_AIRPORT: u16 = 9;
pub(crate) const LM_SKY: u16 = 10;
pub(crate) const LM_METRO: u16 = 11;
pub(crate) const LM_CRANE: u16 = 12;
pub(crate) const LM_HOSPITAL: u16 = 13;
pub(crate) const LM_STADIUM: u16 = 14;
pub(crate) const LM_MARKET: u16 = 15;
pub(crate) const LM_GRANARY: u16 = 16;
pub(crate) const LM_LIGHTHOUSE: u16 = 17;

impl World {
    pub(crate) fn count_kind(&self, v: usize, kind: u16) -> usize {
        self.houses.chunks_exact(4).filter(|c| c[2] as usize == v && c[3] == kind).count()
    }

    /// Las ciudades grandes levantan edificios icónicos según su época: templos y catedrales, estatuas,
    /// fuentes, coliseos y bibliotecas. Cuestan piedra y salen despacio, de uno en uno.
    pub(crate) fn landmarks_tick(&mut self) {
        self.ensure_extra();
        let phase = (self.tick / 100) as usize % 4;
        for v in 0..self.villages.len() {
            if v % 4 != phase {
                continue;
            }
            let vil = &self.villages[v];
            if !vil.alive || !vil.hall || vil.pop < 70 {
                continue;
            }
            let (pop, age, k) = (vil.pop, vil.age, vil.kingdom);
            let print = self.tech_lvl(k, 4);
            // (tipo, cuántos querría, piedra que cuesta), por orden de prioridad.
            let metal = self.tech_lvl(k, 1);
            let nav = self.tech_lvl(k, 2);
            let av = self.tech_lvl(k, 5);
            let dock = self.extra.vil[v].dock != u32::MAX;
            self.extra.vdev[v].hospital = self.count_kind(v, LM_HOSPITAL) > 0;
            self.extra.vdev[v].stadium = self.count_kind(v, LM_STADIUM) > 0;
            // Mercado: la plaza genera riqueza; granero: reserva que frena el hambre; faro: mejor pesca.
            if self.count_kind(v, LM_MARKET) > 0 {
                self.extra.vil[v].wealth += 0.8 * self.count_kind(v, LM_MARKET) as f32;
            }
            if self.count_kind(v, LM_GRANARY) > 0 {
                let cap = self.villages[v].capacity;
                self.villages[v].food = self.villages[v].food.max(cap * 0.15 * self.count_kind(v, LM_GRANARY) as f32);
            }
            if self.count_kind(v, LM_LIGHTHOUSE) > 0 {
                self.extra.vdev[v].fish = (self.extra.vdev[v].fish + 0.6).min(100.0);
            }
            let mut wants: Vec<(u16, usize, u32, bool)> = vec![
                (LM_TEMPLE, 1 + (age >= 3 && pop >= 250) as usize, 8, age >= 1 && pop >= 90),
                (LM_STATUE, ((pop / 90) as usize).min(4), 3, age >= 1),
                (LM_FOUNTAIN, 1 + (pop >= 300) as usize, 4, age >= 2 && pop >= 120),
                (LM_COLISEUM, 1 + (age >= 3 && pop >= 400) as usize, 14, age >= 2 && pop >= 170),
                (LM_LIBRARY, 1, 10, age >= 3 && print >= 1 && pop >= 200),
            ];
            // Ciudades modernas: hospitales, aeropuertos, rascacielos, metro, grúas portuarias y estadios.
            wants.extend([
                (LM_HOSPITAL, 1 + (pop >= 400) as usize, 6, print >= 2 && age >= 2 && pop >= 120),
                (LM_STADIUM, 1, 12, age >= 3 && pop >= 300),
                (LM_SKY, ((pop / 400) as usize).min(6), 10, age >= 3 && metal >= 3 && pop >= 300),
                (LM_METRO, 1 + (pop >= 900) as usize, 12, age >= 3 && metal >= 3 && pop >= 500),
                (LM_AIRPORT, 1, 14, av >= 1 && pop >= 250),
                (LM_CRANE, 1, 8, dock && nav >= 3 && pop >= 150),
                // Distritos de la ciudad: mercado, graneros y faros en los puertos.
                (LM_MARKET, 1 + (pop >= 500) as usize, 6, age >= 1 && pop >= 100),
                (LM_GRANARY, 1 + (pop >= 350) as usize, 5, age >= 1 && pop >= 80),
                (LM_LIGHTHOUSE, 1, 7, dock && nav >= 1 && pop >= 100),
            ]);
            for (kind, n, cost, ok) in wants {
                if !ok || self.count_kind(v, kind) >= n || self.villages[v].stock[1] < cost {
                    continue;
                }
                if self.place_landmark(v, kind) {
                    self.villages[v].stock[1] -= cost;
                    // Solo la primera obra de cada tipo en cada reino llega a la crónica.
                    let first = self.houses.chunks_exact(4).filter(|c| c[3] == kind && self.villages[c[2] as usize].kingdom == k).count() == 1;
                    if first && matches!(kind, LM_COLISEUM | LM_LIBRARY) {
                        let name = if kind == LM_COLISEUM { "el Coliseo" } else { "la Gran Biblioteca" };
                        let text = format!("{} inaugura {name} en {}", self.kingdoms[k as usize].name, self.villages[v].name);
                        self.chron(0, text);
                    }
                    break;
                }
            }
        }
    }

    /// Busca hueco libre cerca del centro para un edificio icónico.
    pub(crate) fn place_landmark(&mut self, v: usize, kind: u16) -> bool {
        let size = building_size(kind) as i32;
        let (cx, cy, houses) = (self.villages[v].x, self.villages[v].y, self.villages[v].houses);
        for _ in 0..40 {
            let a = self.rng.f32() * TAU;
            let r = 3.0 + self.rng.f32() * (3.0 + (houses as f32 + 1.0).sqrt() * 1.6);
            let (x, y) = ((cx + a.cos() * r) as i32, (cy + a.sin() * r) as i32);
            if self.footprint_free(x, y, size, false) {
                self.place_building(v, x, y, kind);
                return true;
            }
        }
        false
    }
}
