use super::extra::*;
use super::*;

/// Evento de exploración (kind 34): b = 0 continente descubierto, 1 colonia de ultramar; el continente va en b >> 8.
const EV_EXPLORE: u32 = 34;
const CONT_NAMES: [&str; 26] = [
    "Aurelia", "Boreal", "Calidón", "Dravia", "Eskara", "Faluna", "Garmund", "Hesperia", "Ilmar", "Jotun", "Kavara", "Lorien", "Maravia", "Nordhal", "Ostara", "Pelagia", "Quiral", "Rhodia", "Sivana", "Thalassa", "Umbria",
    "Valdoria", "Westmar", "Xandria", "Yskaria", "Zephyra",
];
const MAX_CONT: usize = 60;

impl World {
    pub(crate) fn continent_name(&self, id: usize) -> String {
        if id == 0 {
            return String::new();
        }
        let n = CONT_NAMES.len();
        let rot = (self.seed as usize) % n;
        if id <= n {
            CONT_NAMES[(id - 1 + rot) % n].to_string()
        } else {
            format!("Tierra {id}")
        }
    }

    /// Etiqueta los continentes (componentes de tierra grandes) de mayor a menor; los islotes quedan en 0.
    pub(crate) fn label_continents(&mut self) {
        let n = self.tiles.len();
        let w = self.w as usize;
        let land = |t: u8| walkable(t) || t == MOUNTAIN;
        let mut lab = vec![0u16; n];
        let mut comps: Vec<(u32, usize)> = Vec::new();
        let mut stack: Vec<u32> = Vec::new();
        for start in 0..n {
            if lab[start] != 0 || !land(self.tiles[start]) {
                continue;
            }
            let id = comps.len() as u16 + 1;
            if comps.len() >= 65_000 {
                break;
            }
            lab[start] = id;
            stack.push(start as u32);
            let mut size = 0u32;
            while let Some(i) = stack.pop() {
                size += 1;
                let i = i as usize;
                let (x, y) = (i % w, i / w);
                let mut push = |j: usize| {
                    if lab[j] == 0 && land(self.tiles[j]) {
                        lab[j] = id;
                        stack.push(j as u32);
                    }
                };
                if x > 0 {
                    push(i - 1);
                }
                if x + 1 < w {
                    push(i + 1);
                }
                if y > 0 {
                    push(i - w);
                }
                if i + w < n {
                    push(i + w);
                }
            }
            comps.push((size, start));
        }
        let mut order: Vec<usize> = (0..comps.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(comps[i].0));
        let mut map = vec![0u8; comps.len() + 1];
        let mut info = vec![(0.0f32, 0.0f32, 0u32)];
        for (rank, &ci) in order.iter().enumerate() {
            if rank >= MAX_CONT || comps[ci].0 < 250 {
                break;
            }
            map[ci + 1] = rank as u8 + 1;
            let a = comps[ci].1;
            info.push(((a % w) as f32, (a / w) as f32, comps[ci].0));
        }
        self.extra.cont = lab.iter().map(|&l| map[l as usize]).collect();
        self.extra.cont_info = info;
    }

    pub(crate) fn cont_at(&self, x: f32, y: f32) -> u8 {
        let (ix, iy) = (x as i32, y as i32);
        if ix < 0 || iy < 0 || ix >= self.w as i32 || iy >= self.h as i32 {
            return 0;
        }
        self.extra.cont.get(iy as usize * self.w as usize + ix as usize).copied().unwrap_or(0)
    }

    /// Cada 100 ticks: llegan las expediciones y los reinos con navegación mandan barcos a descubrir y colonizar.
    pub(crate) fn explore_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        let mut i = 0;
        while i < self.extra.expeditions.len() {
            if self.extra.expeditions[i].arrive <= now {
                let e = self.extra.expeditions.remove(i);
                self.land_expedition(e);
            } else {
                i += 1;
            }
        }
        for k in 0..self.kingdoms.len() {
            if !self.kingdoms[k].alive || self.tech_lvl(k as u16, 2) < 1 || self.extra.expeditions.iter().any(|e| e.k as usize == k) {
                continue;
            }
            let port = (0..self.villages.len())
                .filter(|&v| self.villages[v].alive && self.villages[v].kingdom as usize == k && self.extra.vil[v].dock != u32::MAX)
                .max_by_key(|&v| self.villages[v].pop);
            let Some(p) = port else { continue };
            let (px, py, pop) = (self.villages[p].x, self.villages[p].y, self.villages[p].pop);
            let home = self.cont_at(px, py);
            if home > 0 {
                self.extra.dev[k].explored |= 1u64 << home;
            }
            if pop < 60 {
                continue;
            }
            let nav = self.tech_lvl(k as u16, 2) as f32;
            let roll = self.rng.f32();
            let known = self.extra.dev[k].explored;
            if roll < 0.03 + 0.02 * nav {
                // Exploración: la tierra desconocida más cercana al puerto.
                let best = (1..self.extra.cont_info.len())
                    .filter(|&c| known & (1u64 << c) == 0)
                    .min_by(|&a, &b| {
                        let da = (self.extra.cont_info[a].0 - px).powi(2) + (self.extra.cont_info[a].1 - py).powi(2);
                        let db = (self.extra.cont_info[b].0 - px).powi(2) + (self.extra.cont_info[b].1 - py).powi(2);
                        da.partial_cmp(&db).unwrap()
                    });
                if let Some(c) = best {
                    let (tx, ty, _) = self.extra.cont_info[c];
                    self.send_expedition(k as u16, p as u16, tx, ty, 0, c as u8, 0);
                }
            } else if roll < 0.08 + 0.02 * nav && self.extra.kin[k].treasury > 20.0 && pop >= 100 {
                // Colonización de ultramar en un continente ya conocido, distinto del propio.
                let cands: Vec<usize> = (1..self.extra.cont_info.len()).filter(|&c| known & (1u64 << c) != 0 && c as u8 != home).collect();
                if cands.is_empty() {
                    continue;
                }
                let c = cands[self.rng.range(cands.len() as u32) as usize];
                let mut site = None;
                for _ in 0..260 {
                    let x = self.rng.f32() * self.w as f32;
                    let y = self.rng.f32() * self.h as f32;
                    if self.cont_at(x, y) as usize != c {
                        continue;
                    }
                    if self.nearest_village(x, y).map_or(false, |(_, d2)| d2 < 30.0 * 30.0) {
                        continue;
                    }
                    if self.site_score(x, y, 2).is_some() {
                        site = Some((x, y));
                        break;
                    }
                }
                if let Some((x, y)) = site {
                    let settlers = (pop / 6).clamp(15, 120);
                    self.extra.kin[k].treasury -= 15.0;
                    self.send_expedition(k as u16, p as u16, x, y, 1, c as u8, settlers);
                }
            }
        }
    }

    fn send_expedition(&mut self, k: u16, from: u16, tx: f32, ty: f32, kind: u8, cont: u8, settlers: u32) {
        let now = self.tick as u32;
        let (fx, fy) = (self.villages[from as usize].x, self.villages[from as usize].y);
        // El barco sigue una ruta por agua: si no hay mar que una los dos puntos, no zarpa.
        let dock = self.extra.vil[from as usize].dock;
        let (sx, sy) = if dock != u32::MAX { ((dock % self.w) as f32, (dock / self.w) as f32) } else { (fx, fy) };
        let Some(path) = self.sea_route(sx, sy, tx, ty) else { return };
        let mut len = 0.0;
        for p in path.windows(2) {
            len += (((p[1].0 as f32 - p[0].0 as f32).powi(2)) + ((p[1].1 as f32 - p[0].1 as f32).powi(2))).sqrt();
        }
        let dur = (len / 1.2).clamp(150.0, 3000.0) as u32;
        self.extra.expeditions.push(Expedition { k, from, fx, fy, tx, ty, start: now, arrive: now + dur, kind, cont, settlers, path });
    }

    /// Ruta marítima entre dos puntos: búsqueda en una cuadrícula gruesa de celdas de agua (8 vecinos sin cortar esquinas).
    pub(crate) fn sea_route(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Option<Vec<(u16, u16)>> {
        const C: i32 = 6;
        let (w, h) = (self.w as i32, self.h as i32);
        let (gw, gh) = ((w + C - 1) / C, (h + C - 1) / C);
        let water = |gx: i32, gy: i32| -> bool {
            if gx < 0 || gy < 0 || gx >= gw || gy >= gh {
                return false;
            }
            let mut n = 0;
            for (ox, oy) in [(3, 3), (1, 1), (5, 1), (1, 5), (5, 5)] {
                let (x, y) = ((gx * C + ox).min(w - 1), (gy * C + oy).min(h - 1));
                if matches!(self.tiles[(y * w + x) as usize], DEEP | WATER) {
                    n += 1;
                }
            }
            n >= 4
        };
        let snap = |x: f32, y: f32| -> Option<(i32, i32)> {
            let (cx, cy) = ((x as i32) / C, (y as i32) / C);
            for r in 0..=10i32 {
                let mut best: Option<(i32, i32, i32)> = None;
                for dy in -r..=r {
                    for dx in -r..=r {
                        if dx.abs().max(dy.abs()) != r {
                            continue;
                        }
                        if water(cx + dx, cy + dy) {
                            let d = dx * dx + dy * dy;
                            if best.map_or(true, |b| d < b.2) {
                                best = Some((cx + dx, cy + dy, d));
                            }
                        }
                    }
                }
                if let Some((a, b, _)) = best {
                    return Some((a, b));
                }
            }
            None
        };
        let (s, g) = (snap(x0, y0)?, snap(x1, y1)?);
        let idx = |c: (i32, i32)| (c.1 * gw + c.0) as usize;
        let mut prev = vec![u32::MAX; (gw * gh) as usize];
        let mut queue = std::collections::VecDeque::new();
        prev[idx(s)] = idx(s) as u32;
        queue.push_back(s);
        let mut found = false;
        while let Some(c) = queue.pop_front() {
            if c == g {
                found = true;
                break;
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let n = (c.0 + dx, c.1 + dy);
                if !water(n.0, n.1) || prev[idx(n)] != u32::MAX {
                    continue;
                }
                if dx != 0 && dy != 0 && !(water(c.0 + dx, c.1) && water(c.0, c.1 + dy)) {
                    continue;
                }
                prev[idx(n)] = idx(c) as u32;
                queue.push_back(n);
            }
        }
        if !found {
            return None;
        }
        let mut cells = vec![g];
        let mut cur = idx(g);
        while cur != idx(s) {
            cur = prev[cur] as usize;
            cells.push(((cur as i32) % gw, (cur as i32) / gw));
        }
        cells.reverse();
        let mut out: Vec<(u16, u16)> = vec![(x0 as u16, y0 as u16)];
        for (i, c) in cells.iter().enumerate() {
            if i % 2 == 0 || i == cells.len() - 1 {
                out.push(((c.0 * C + C / 2) as u16, (c.1 * C + C / 2) as u16));
            }
        }
        out.push((x1 as u16, y1 as u16));
        Some(out)
    }

    fn land_expedition(&mut self, e: Expedition) {
        let k = e.k as usize;
        if !self.kingdoms.get(k).map_or(false, |x| x.alive) {
            return;
        }
        let cname = self.continent_name(e.cont as usize);
        if e.kind == 0 {
            self.extra.dev[k].explored |= 1u64 << e.cont;
            self.extra.kin[k].legit = (self.extra.kin[k].legit + 3.0).min(100.0);
            let foreign = self.villages.iter().any(|v| v.alive && v.kingdom != e.k && self.cont_at(v.x, v.y) == e.cont);
            let text = if foreign { format!("{} llega a {cname} y encuentra pueblos que no conocía", self.kingdoms[k].name) } else { format!("{} descubre {cname}, una tierra deshabitada", self.kingdoms[k].name) };
            self.chron(2, text);
            self.event(EV_EXPLORE, e.k as u32, (e.cont as u32) << 8);
            self.add_figure(3, e.k, format!("descubre {cname}"), String::new());
            return;
        }
        // Colonia: se funda si el sitio sigue libre.
        if self.nearest_village(e.tx, e.ty).map_or(false, |(_, d2)| d2 < VILLAGE_GAP * VILLAGE_GAP) {
            return;
        }
        let from = if self.villages.get(e.from as usize).map_or(false, |v| v.alive && v.kingdom == e.k) {
            e.from
        } else {
            match (0..self.villages.len()).find(|&v| self.villages[v].alive && self.villages[v].kingdom == e.k) {
                Some(v) => v as u16,
                None => return,
            }
        };
        let nv = self.found_village(e.tx, e.ty, Some(from));
        self.ensure_extra();
        let mut moved = 0;
        for i in 0..self.home.len() {
            if moved >= e.settlers {
                break;
            }
            if self.home[i] == from && self.job[i] != 4 {
                let j = self.job[i] as usize;
                if j > 0 {
                    let o = &mut self.villages[from as usize];
                    o.jobs[j - 1] = o.jobs[j - 1].saturating_sub(1);
                }
                self.job[i] = 0;
                self.task[i] = u32::MAX;
                self.work[i] = 0;
                self.hp[i] = 8;
                self.tvil[i] = NONE;
                self.flags[i] &= !(4 | 8);
                self.home[i] = nv;
                self.pos[2 * i] = e.tx;
                self.pos[2 * i + 1] = e.ty;
                self.target[2 * i] = e.tx;
                self.target[2 * i + 1] = e.ty;
                self.wait[i] = 0;
                moved += 1;
            }
        }
        let old = &mut self.villages[from as usize];
        old.pop = old.pop.saturating_sub(moved);
        let new = &mut self.villages[nv as usize];
        new.pop += moved;
        new.peak_pop = new.peak_pop.max(new.pop);
        // El pueblo de ultramar empieza a diferenciarse: su cultura mezcla la de la metrópoli con la tierra nueva.
        let base = self.extra.vdev.get(from as usize).map_or(NO_CULT, |d| d.culture);
        if base != NO_CULT && self.extra.cultures.len() < 400 {
            let first = self.extra.cultures[base as usize].name.split('-').next().unwrap_or("").to_string();
            let name = format!("{first}-{cname}");
            let c = match self.extra.cultures.iter().position(|c| c.name == name) {
                Some(i) => i as u16,
                None => {
                    self.extra.cultures.push(Culture { name, born: self.tick as u32 });
                    (self.extra.cultures.len() - 1) as u16
                }
            };
            self.extra.vdev[nv as usize].culture = c;
        }
        let text = format!("{} funda {} en {cname}, al otro lado del mar", self.kingdoms[k].name, self.villages[nv as usize].name);
        self.chron(2, text);
        self.event(EV_EXPLORE, e.k as u32, 1 | (e.cont as u32) << 8);
    }
}

#[wasm_bindgen]
impl World {
    /// Barcos de expedición en ruta: [x origen, y origen, x destino, y destino, progreso 0..1, reino, tipo, x actual, y actual] cada uno.
    pub fn expeditions_info(&self) -> Vec<f32> {
        let now = self.tick as u32;
        let mut out = Vec::new();
        for e in &self.extra.expeditions {
            let t = (now.wrapping_sub(e.start) as f32 / (e.arrive - e.start).max(1) as f32).clamp(0.0, 1.0);
            let (px, py) = path_point(&e.path, t);
            out.extend_from_slice(&[e.fx, e.fy, e.tx, e.ty, t, e.k as f32, e.kind as f32, px, py]);
        }
        out
    }

    /// Ruta marítima de una expedición como pares x, y.
    pub fn expedition_path(&self, i: u32) -> Vec<f32> {
        self.extra.expeditions.get(i as usize).map_or(Vec::new(), |e| e.path.iter().flat_map(|p| [p.0 as f32, p.1 as f32]).collect())
    }

    pub fn continent_name_of(&self, id: u32) -> String {
        self.continent_name(id as usize)
    }

    /// Continente de un punto (0 = ninguno).
    pub fn continent_at(&self, x: f32, y: f32) -> u32 {
        self.cont_at(x, y) as u32
    }

    /// Continentes: [id, x, y, tiles] por cada uno.
    pub fn continents_info(&self) -> Vec<f32> {
        let mut out = Vec::new();
        for (i, c) in self.extra.cont_info.iter().enumerate().skip(1) {
            out.extend_from_slice(&[i as f32, c.0, c.1, c.2 as f32]);
        }
        out
    }

    /// Continentes que un reino conoce (ids).
    pub fn kingdom_explored(&self, id: u32) -> Vec<u32> {
        let m = self.extra.dev.get(id as usize).map_or(0, |d| d.explored);
        (1..64u32).filter(|c| m & (1u64 << c) != 0).collect()
    }
}

/// Punto de una ruta a la fracción `t` de su longitud.
fn path_point(path: &[(u16, u16)], t: f32) -> (f32, f32) {
    if path.is_empty() {
        return (0.0, 0.0);
    }
    let seg = |a: (u16, u16), b: (u16, u16)| (((b.0 as f32 - a.0 as f32).powi(2)) + ((b.1 as f32 - a.1 as f32).powi(2))).sqrt();
    let total: f32 = path.windows(2).map(|p| seg(p[0], p[1])).sum();
    let mut left = total * t;
    for p in path.windows(2) {
        let l = seg(p[0], p[1]);
        if left <= l || l == 0.0 {
            let u = if l > 0.0 { left / l } else { 0.0 };
            return (p[0].0 as f32 + (p[1].0 as f32 - p[0].0 as f32) * u, p[0].1 as f32 + (p[1].1 as f32 - p[0].1 as f32) * u);
        }
        left -= l;
    }
    let last = path[path.len() - 1];
    (last.0 as f32, last.1 as f32)
}
