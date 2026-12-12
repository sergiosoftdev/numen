use super::extra::*;
use super::*;

/// Evento de personajes (kind 36): a = reino, b = tipo | índice << 8 | (1 si muere) << 4.
const EV_FIGURE: u32 = 36;
pub(crate) const FIGURE_KINDS: [&str; 4] = ["Héroe", "Profeta", "Sabio", "Descubridor"];
const HERO_DEEDS: [&str; 5] = ["rompió un asedio con un puñado de hombres", "salvó a la población de una crecida", "frenó a un ejército invasor en un paso de montaña", "sofocó una revuelta sin derramar sangre", "cruzó el desierto para pedir auxilio"];
const PROPHET_DOCTRINES: [&str; 5] = ["el perdón de las deudas", "la vida austera", "la hermandad de los pueblos", "el culto a los ancestros", "el juicio de los justos"];
const SAGE_WORKS: [&str; 8] = ["Tratado de los Astros", "Compendio de Medicina", "Crónica de los Reinos", "Elementos de Geometría", "Arte de la Navegación", "Libro de las Cosechas", "Código de Leyes", "Atlas del Mundo"];

impl World {
    pub(crate) fn add_figure(&mut self, kind: u8, k: u16, bio: String, work: String) {
        let seed = self.rng.next_u64() as u32;
        let female = self.rng.f32() < 0.4;
        let name = crate::names::person(seed, female);
        let life = 1800 + self.rng.range(3000);
        let now = self.tick as u32;
        self.extra.figures.push(Figure { name: name.clone(), kind, k, born: now, life, died: 0, bio: bio.clone(), work });
        if self.extra.figures.len() > 300 {
            self.extra.figures.remove(0);
        }
        let idx = self.extra.figures.len() as u32 - 1;
        self.chron(if kind == 2 { 3 } else { 6 }, format!("{} {name} de {}: {bio}", FIGURE_KINDS[kind as usize], self.kingdoms[k as usize].name));
        self.event(EV_FIGURE, k as u32, kind as u32 | idx << 8);
    }

    /// Peaje: los pasos fortificados dan renta a quien los controla.
    fn pass_tolls(&mut self) {
        for i in 0..self.extra.passes.len() {
            let (k, fort) = self.pass_state(self.extra.passes[i]);
            if fort && k != NONE {
                self.extra.kin[k as usize].treasury += 0.4;
            }
        }
    }

    /// Cada 100 ticks: nacen personajes ligados a lo que pasa en cada reino y mueren los viejos.
    pub(crate) fn figures_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        self.pass_tolls();
        for i in 0..self.extra.figures.len() {
            let f = &self.extra.figures[i];
            if f.died == 0 && now.wrapping_sub(f.born) > f.life {
                self.extra.figures[i].died = now.max(1);
            }
        }
        for k in 0..self.kingdoms.len() {
            if !self.kingdoms[k].alive || self.kingdoms[k].pop < 80 {
                continue;
            }
            let pop = self.kingdoms[k].pop as f32;
            let at_war = self.wars.iter().any(|w| w.0 as usize == k || w.1 as usize == k);
            let alive_kind = |s: &Self, kind: u8| s.extra.figures.iter().filter(|f| f.k as usize == k && f.kind == kind && f.died == 0).count();
            let scale = (pop / 400.0).min(3.0);
            // Héroe: en tiempo de guerra o catástrofe.
            if (at_war || self.drought > 0) && alive_kind(self, 0) < 2 && self.rng.f32() < 0.012 * scale {
                let deed = HERO_DEEDS[self.rng.range(HERO_DEEDS.len() as u32) as usize];
                self.add_figure(0, k as u16, deed.to_string(), String::new());
                self.extra.kin[k].legit = (self.extra.kin[k].legit + 5.0).min(100.0);
                if let Some(c) = self.extra.camp.get_mut(k) {
                    c.morale = (c.morale + 12.0).min(100.0);
                }
            }
            // Profeta: cuando la gente anda descontenta o la fe flaquea.
            if alive_kind(self, 1) < 1 && self.extra.kin[k].legit < 70.0 && self.rng.f32() < 0.006 * scale {
                let d = PROPHET_DOCTRINES[self.rng.range(PROPHET_DOCTRINES.len() as u32) as usize];
                self.add_figure(1, k as u16, format!("predica {d}"), String::new());
                self.extra.kin[k].legit = (self.extra.kin[k].legit + 6.0).min(100.0);
            }
            // Sabio: las ciudades grandes con bibliotecas los crían; dejan una obra y adelantan la técnica.
            let libs = self.libraries_of(k as u16) as f32;
            if alive_kind(self, 2) < 2 && self.rng.f32() < (0.004 + 0.01 * libs.min(3.0)) * scale {
                let w = SAGE_WORKS[self.rng.range(SAGE_WORKS.len() as u32) as usize].to_string();
                let t = self.rng.range(TECHS as u32) as usize;
                let tv = &mut self.extra.dev[k].tech[t];
                *tv = (*tv + 0.05).min(5.0);
                self.add_figure(2, k as u16, format!("escribe la obra «{w}»"), w);
            }
        }
    }

    /// Detecta pasos estratégicos: pasillos de tierra estrechos entre mar o montaña con terreno abierto a ambos lados.
    pub(crate) fn find_passes(&mut self) {
        let (w, h) = (self.w as i32, self.h as i32);
        let t = &self.tiles;
        let open = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && walkable(t[(y * w + x) as usize]);
        let mut found: Vec<(u16, u16, u8, i32)> = Vec::new();
        let step = 8;
        let mut gy = step;
        while gy < h - step {
            let mut gx = step;
            while gx < w - step {
                if open(gx, gy) {
                    for horizontal in [true, false] {
                        let (dx, dy) = if horizontal { (1, 0) } else { (0, 1) };
                        let (mut a, mut b) = (0, 0);
                        while a < 9 && open(gx - dx * (a + 1), gy - dy * (a + 1)) {
                            a += 1;
                        }
                        while b < 9 && open(gx + dx * (b + 1), gy + dy * (b + 1)) {
                            b += 1;
                        }
                        let width = a + b + 1;
                        if a == 9 || b == 9 || width > 9 {
                            continue;
                        }
                        // Terreno abierto a lo largo del pasillo, a un lado y al otro.
                        let (px, py) = (dy, dx);
                        let mut ends = [0, 0];
                        for (side, sgn) in [(0usize, -1i32), (1, 1)] {
                            for d in (8..24).step_by(3) {
                                for o in -4..=4 {
                                    if open(gx + px * d * sgn + dx * o, gy + py * d * sgn + dy * o) {
                                        ends[side] += 1;
                                    }
                                }
                            }
                        }
                        if ends[0] >= 20 && ends[1] >= 20 {
                            // Montaña a los lados = puerto de montaña; si no, un istmo.
                            let ma = t[((gy - dy * (a + 1)).clamp(0, h - 1) * w + (gx - dx * (a + 1)).clamp(0, w - 1)) as usize] == MOUNTAIN;
                            let mb = t[((gy + dy * (b + 1)).clamp(0, h - 1) * w + (gx + dx * (b + 1)).clamp(0, w - 1)) as usize] == MOUNTAIN;
                            found.push((gx as u16, gy as u16, (ma || mb) as u8, width));
                        }
                    }
                }
                gx += step;
            }
            gy += step;
        }
        found.sort_by_key(|f| f.3);
        let mut out: Vec<(u16, u16, u8)> = Vec::new();
        for f in found {
            if out.len() >= 90 {
                break;
            }
            if out.iter().all(|o| ((o.0 as f32 - f.0 as f32).powi(2) + (o.1 as f32 - f.1 as f32).powi(2)).sqrt() > 50.0) {
                out.push((f.0, f.1, f.2));
            }
        }
        self.extra.passes = out;
    }

    /// Dueño del paso (reino cuyo territorio lo cubre) y si está fortificado.
    fn pass_state(&self, p: (u16, u16, u8)) -> (u16, bool) {
        let idx = p.1 as usize * self.w as usize + p.0 as usize;
        let o = self.tile_owner.get(idx).copied().unwrap_or(NONE);
        if o == NONE {
            return (NONE, false);
        }
        let k = self.villages.get(o as usize).map_or(NONE, |v| v.kingdom);
        if k == NONE {
            return (NONE, false);
        }
        (k, self.tech_lvl(k, 1) >= 1 && self.villages[o as usize].pop >= 25)
    }
}

#[wasm_bindgen]
impl World {
    /// Pasos estratégicos: [x, y, tipo (0 istmo, 1 puerto de montaña), dueño (-1 ninguno), fortificado] cada uno.
    pub fn passes_info(&self) -> Vec<f32> {
        let mut out = Vec::new();
        for &p in &self.extra.passes {
            let (k, fort) = self.pass_state(p);
            out.extend_from_slice(&[p.0 as f32, p.1 as f32, p.2 as f32, if k == NONE { -1.0 } else { k as f32 }, fort as u8 as f32]);
        }
        out
    }

    /// Personajes: líneas «tipo\treino\tnombre\tnacimiento\tmuerte\tbiografía\tobra».
    pub fn figures_list(&self) -> String {
        self.extra.figures.iter().rev().take(80).map(|f| format!("{}\t{}\t{}\t{}\t{}\t{}\t{}", f.kind, f.k, f.name, f.born, f.died, f.bio, f.work)).collect::<Vec<_>>().join("\n")
    }

    /// Línea de un personaje por índice: «tipo\treino\tnombre\tbiografía».
    pub fn figure_line(&self, i: u32) -> String {
        self.extra.figures.get(i as usize).map_or(String::new(), |f| format!("{}\t{}\t{}\t{}", f.kind, f.k, f.name, f.bio))
    }

    pub fn figure_kind_name(&self, k: u32) -> String {
        FIGURE_KINDS.get(k as usize).map_or(String::new(), |s| s.to_string())
    }
}
