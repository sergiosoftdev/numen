use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::extra::*;
use super::*;

const FLOW_RADIUS: u16 = 170;
/// Campos de flujo guardados a la vez en un mapa de 1024²; en mapas mayores se reducen para no gastar memoria.
const MAX_FLOWS_BASE: usize = 40;
const DIRS8: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

impl World {
    /// Dimensiona el estado extra a lo que hay ahora en el mundo.
    pub(crate) fn ensure_extra(&mut self) {
        let n = self.tiles.len();
        if self.extra.road.len() != n {
            self.extra.road = vec![0; n];
        }
        if self.extra.fallout.len() != n {
            self.extra.fallout = vec![0; n];
        }
        while self.extra.vil.len() < self.villages.len() {
            self.extra.vil.push(VillageEx::default());
        }
        while self.extra.kin.len() < self.kingdoms.len() {
            let mut k = KingdomEx::default();
            // El carácter y el nombre de la moneda salen del reloj y de lo ya fundado, sin gastar el generador de la partida.
            let seed = self.extra.kin.len() as u32 * 2654435761 ^ self.seed;
            k.character = ((seed >> 7) % 4) as u8;
            k.coin = ((seed >> 13) % 10) as u8;
            k.religion = ((seed >> 5) % 8) as u8;
            k.leader_trait = ((seed >> 9) % 6) as u8;
            k.leader_female = (seed >> 11) & 1 == 1;
            k.leader = crate::names::person(seed, k.leader_female);
            k.leader_born = self.tick as u32;
            k.leader_since = self.tick as u32;
            k.leader_life = 12_000 + (seed >> 4) % 16_000;
            k.tax = 0.06 + ((seed >> 3) % 8) as f32 * 0.01;
            self.extra.kin.push(k);
        }
        while self.extra.fvil.len() < self.villages.len() {
            self.extra.fvil.push(VillageFin::default());
        }
        while self.extra.fin.len() < self.kingdoms.len() {
            let mut f = KingdomFin::default();
            f.rate = 0.02 + ((self.extra.fin.len() as u32 * 2654435761 ^ self.seed) >> 11) as f32 % 5.0 * 0.01;
            self.extra.fin.push(f);
        }
        while self.extra.camp.len() < self.kingdoms.len() {
            self.extra.camp.push(Campaign::default());
        }
        while self.extra.cap_fell.len() < self.kingdoms.len() {
            self.extra.cap_fell.push(0);
        }
        while self.extra.vdev.len() < self.villages.len() {
            self.extra.vdev.push(VillageDev::default());
        }
        while self.extra.dev.len() < self.kingdoms.len() {
            let mut d = KingdomDev::default();
            d.spies = 3.0 + (self.extra.dev.len() as u32 * 2654435761 ^ self.seed) as f32 % 8.0;
            self.extra.dev.push(d);
        }
        if self.extra.metals[0] <= 0.0 {
            self.extra.metals = [30.0, 8.0];
        }
        if self.extra.astar.g.len() != n {
            self.extra.astar = AStar::new(n);
        }
        self.extra.ver = EXTRA_VER;
    }

    fn set_road(&mut self, idx: usize, level: u8) {
        if idx >= self.tiles.len() || self.building[idx] || !walkable(self.tiles[idx]) {
            return;
        }
        if self.tiles[idx] == FOREST {
            // Se talan los árboles para abrir el camino.
            self.tiles[idx] = GRASS;
            self.res_kind[idx] = R_NONE;
            self.res_amt[idx] = 0;
            self.res_max[idx] = 0;
            self.extra.tiles_version += 1;
        }
        if self.res_kind[idx] == R_STONE && self.tiles[idx] != MOUNTAIN {
            self.res_kind[idx] = R_NONE;
            self.res_amt[idx] = 0;
            self.res_max[idx] = 0;
        }
        self.field[idx] = 0;
        if self.extra.road[idx] < level {
            self.extra.road[idx] = level;
            self.extra.road_version += 1;
            if let Some(b) = self.extra.road_bits.get_mut(idx >> 6) {
                *b |= 1 << (idx & 63);
            }
        }
    }

    fn road_at(&mut self, x: i32, y: i32, level: u8) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        self.set_road(y as usize * self.w as usize + x as usize, level);
    }

    /// Camino en L entre dos tiles.
    pub(crate) fn lay_line(&mut self, from: (i32, i32), to: (i32, i32), level: u8) {
        let (mut x, mut y) = from;
        while x != to.0 {
            self.road_at(x, y, level);
            x += (to.0 - x).signum();
        }
        while y != to.1 {
            self.road_at(x, y, level);
            y += (to.1 - y).signum();
        }
        self.road_at(x, y, level);
    }

    /// Une la puerta de una casa nueva con la plaza del ayuntamiento.
    pub(crate) fn lay_house_road(&mut self, v: usize, hx: i32, hy: i32) {
        self.ensure_extra();
        let front = self.extra.vil[v].front;
        if front == u32::MAX {
            return;
        }
        let w = self.w as i32;
        let level = self.villages[v].age + 1;
        self.lay_line((hx, hy + 2), (front as i32 % w, front as i32 / w), level);
        if self.villages[v].stock[0] > 0 {
            self.villages[v].stock[0] -= 1;
        }
    }

    /// Plaza delante del ayuntamiento.
    pub(crate) fn lay_plaza(&mut self, v: usize, hall_x: i32, hall_y: i32) {
        self.ensure_extra();
        let w = self.w as usize;
        let (fx, fy) = (hall_x + 1, hall_y + 3);
        if fx < 0 || fy < 0 || fx >= self.w as i32 || fy >= self.h as i32 {
            return;
        }
        let front = fy as usize * w + fx as usize;
        if !walkable(self.tiles[front]) {
            return;
        }
        self.extra.vil[v].front = front as u32;
        let level = self.villages[v].age + 1;
        self.lay_line((hall_x - 1, hall_y + 3), (hall_x + 3, hall_y + 3), level);
        self.lay_line((hall_x + 1, hall_y + 3), (hall_x + 1, hall_y + 5), level);
    }

    fn path_cost(&self, idx: usize, sea: bool) -> f32 {
        if sea {
            return if matches!(self.tiles[idx], DEEP | WATER) { 1.0 } else { f32::INFINITY };
        }
        if self.building[idx] {
            return f32::INFINITY;
        }
        let base = match self.tiles[idx] {
            GRASS => 1.0,
            SAND => 1.25,
            FOREST => 2.4,
            _ => return f32::INFINITY,
        };
        if self.extra.road[idx] > 0 {
            base * 0.35
        } else {
            base
        }
    }

    /// A* sobre el terreno andable; las carreteras ya hechas son mucho más baratas.
    pub(crate) fn astar_path(&mut self, from: usize, to: usize, max_nodes: usize, sea: bool) -> Option<Vec<u32>> {
        let w = self.w as i32;
        let h = self.h as i32;
        let n = self.tiles.len();
        let mut a = std::mem::take(&mut self.extra.astar);
        if a.g.len() != n {
            a = AStar::new(n);
        }
        a.cur += 1;
        let cur = a.cur;
        let (tx, ty) = (to as i32 % w, to as i32 / w);
        let heur = |idx: usize| -> f32 {
            let dx = ((idx as i32 % w) - tx).abs() as f32;
            let dy = ((idx as i32 / w) - ty).abs() as f32;
            (dx.max(dy) + 0.414 * dx.min(dy)) * 0.5
        };
        let mut heap: BinaryHeap<Reverse<(u32, u32)>> = BinaryHeap::new();
        a.g[from] = 0.0;
        a.stamp[from] = cur;
        a.parent[from] = u32::MAX;
        heap.push(Reverse(((heur(from) * 16.0) as u32, from as u32)));
        let mut expanded = 0;
        let mut found = false;
        while let Some(Reverse((_, c))) = heap.pop() {
            let c = c as usize;
            if c == to {
                found = true;
                break;
            }
            expanded += 1;
            if expanded > max_nodes {
                break;
            }
            let (x, y) = (c as i32 % w, c as i32 / w);
            let gc = a.g[c];
            for (dx, dy) in DIRS8 {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= w || ny >= h {
                    continue;
                }
                let ni = (ny * w + nx) as usize;
                let cost = self.path_cost(ni, sea);
                if !cost.is_finite() {
                    continue;
                }
                let step = if dx != 0 && dy != 0 { 1.414 } else { 1.0 };
                let g = gc + cost * step;
                if a.stamp[ni] != cur || g < a.g[ni] {
                    a.stamp[ni] = cur;
                    a.g[ni] = g;
                    a.parent[ni] = c as u32;
                    heap.push(Reverse((((g + heur(ni)) * 16.0) as u32, ni as u32)));
                }
            }
        }
        let result = if found {
            let mut path = vec![to as u32];
            let mut c = to;
            while a.parent[c] != u32::MAX {
                c = a.parent[c] as usize;
                path.push(c as u32);
            }
            path.reverse();
            Some(path)
        } else {
            None
        };
        self.extra.astar = a;
        result
    }

    /// Conexiones por carretera entre aldeas del mismo reino y obras en marcha.
    pub(crate) fn infra_tick(&mut self) {
        self.ensure_extra();
        let n = self.villages.len();
        let w = self.w as usize;
        self.extra.links.retain(|l| self.villages[l.a as usize].alive && self.villages[l.b as usize].alive);

        let phase = (self.tick / ECO_PERIOD) as usize % 10;
        // Cada A* cuesta: solo se calculan unas pocas rutas nuevas por segundo de simulación.
        let mut astar_budget = 2;
        for v in 0..n {
            if v % 10 != phase {
                continue;
            }
            self.extra.vil[v].link_wait = self.extra.vil[v].link_wait.saturating_sub(1);
            let vil = &self.villages[v];
            if !vil.alive || !vil.hall || vil.pop < 30 || self.extra.vil[v].link_wait > 0 || self.extra.vil[v].front == u32::MAX {
                continue;
            }
            let k = vil.kingdom;
            let (vx, vy) = (vil.x, vil.y);
            let here = self.extra.links.iter().filter(|l| l.a as usize == v || l.b as usize == v).count();
            if here >= 3 {
                continue;
            }
            let mut best: Option<(usize, f32)> = None;
            for u in 0..n {
                let o = &self.villages[u];
                if u == v || !o.alive || !o.hall || self.extra.vil[u].front == u32::MAX {
                    continue;
                }
                // Lo barato primero: la distancia descarta casi todo antes de mirar guerras y enlaces.
                let d2 = (o.x - vx).powi(2) + (o.y - vy).powi(2);
                if d2 >= 55.0 * 55.0 {
                    continue;
                }
                let d = d2.sqrt();
                // Los vecinos de otro reino pesan más lejos: se prefiere conectar el propio reino primero.
                let score = if o.kingdom == k { d } else { d * 1.6 };
                if best.map_or(false, |(_, b)| score >= b) {
                    continue;
                }
                // Mismo reino siempre; con otro reino solo si no hay guerra entre ellos.
                if o.kingdom != k && self.wars.iter().any(|w| (w.0 == k && w.1 == o.kingdom) || (w.1 == k && w.0 == o.kingdom)) {
                    continue;
                }
                if self.extra.links.iter().any(|l| (l.a as usize == v && l.b as usize == u) || (l.a as usize == u && l.b as usize == v)) {
                    continue;
                }
                best = Some((u, score));
            }
            let Some((u, _)) = best else {
                self.extra.vil[v].link_wait = 12;
                continue;
            };
            if astar_budget == 0 {
                continue;
            }
            astar_budget -= 1;
            let (a, b) = (self.extra.vil[v].front as usize, self.extra.vil[u].front as usize);
            match self.astar_path(a, b, 9_000, false) {
                Some(path) if path.len() < 130 => self.extra.links.push(RoadLink { a: v as u16, b: u as u16, path, built: 0, traffic: 0.0 }),
                _ => self.extra.vil[v].link_wait = 25,
            }
        }

        for li in 0..self.extra.links.len() {
            let (a, built, len) = (self.extra.links[li].a as usize, self.extra.links[li].built as usize, self.extra.links[li].path.len());
            if built >= len {
                continue;
            }
            if self.villages[a].stock[0] == 0 {
                continue;
            }
            let level = self.villages[a].age + 1;
            let end = (built + 6).min(len);
            for p in built..end {
                let idx = self.extra.links[li].path[p] as usize;
                self.set_road(idx, level);
            }
            self.extra.links[li].built = end as u32;
            if end % 12 < 6 {
                self.villages[a].stock[0] = self.villages[a].stock[0].saturating_sub(1);
            }
        }
        let _ = w;
    }

    /// Campo de distancias a pie hacia una aldea (se guarda un puñado en caché).
    pub(crate) fn flow_index(&mut self, village: u16) -> Option<usize> {
        if let Some(i) = self.extra.flows.iter().position(|f| f.village == village) {
            self.extra.flows[i].used = self.tick as u32;
            return Some(i);
        }
        if self.extra.flow_budget == 0 {
            return None;
        }
        self.extra.flow_budget -= 1;
        let w = self.w as usize;
        let h = self.h as i32;
        let v = &self.villages[village as usize];
        let start = v.y as usize * w + v.x as usize;
        if !walkable(self.tiles[start]) {
            return None;
        }
        // Se reutiliza el búfer del campo más viejo en vez de reservar uno nuevo por cada cálculo.
        let mut dist = if self.extra.flows.len() >= ((MAX_FLOWS_BASE * 1_048_576) / self.tiles.len().max(1)).clamp(8, MAX_FLOWS_BASE) {
            let oldest = (0..self.extra.flows.len()).min_by_key(|&i| self.extra.flows[i].used).unwrap_or(0);
            let mut d = self.extra.flows.swap_remove(oldest).dist;
            d.fill(u16::MAX);
            d
        } else {
            vec![u16::MAX; self.tiles.len()]
        };
        dist[start] = 0;
        // Búsqueda por frentes y con radio limitado: los ejércitos no necesitan el mapa entero.
        let mut cur: Vec<u32> = vec![start as u32];
        let mut next: Vec<u32> = Vec::new();
        let mut d = 0u16;
        while !cur.is_empty() && d < FLOW_RADIUS {
            d += 1;
            for &c in &cur {
                let c = c as usize;
                let (x, y) = ((c % w) as i32, (c / w) as i32);
                for (dx, dy) in DIRS8 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h {
                        continue;
                    }
                    let ni = ny as usize * w + nx as usize;
                    if dist[ni] != u16::MAX || !walkable(self.tiles[ni]) {
                        continue;
                    }
                    if dx != 0 && dy != 0 && (!walkable(self.tiles[y as usize * w + nx as usize]) || !walkable(self.tiles[ny as usize * w + x as usize])) {
                        continue;
                    }
                    dist[ni] = d;
                    next.push(ni as u32);
                }
            }
            std::mem::swap(&mut cur, &mut next);
            next.clear();
        }
        self.extra.flows.push(Flow { village, used: self.tick as u32, dist });
        Some(self.extra.flows.len() - 1)
    }

    pub(crate) fn flow_cached(&self, village: u16) -> bool {
        self.extra.flows.iter().any(|f| f.village == village)
    }

    /// Distancia a pie (en tiles) desde un punto hasta la aldea, o None si no se llega andando.
    pub(crate) fn flow_dist(&mut self, village: u16, x: f32, y: f32) -> Option<u16> {
        let fi = self.flow_index(village)?;
        let idx = y as usize * self.w as usize + x as usize;
        let d = *self.extra.flows[fi].dist.get(idx)?;
        if d == u16::MAX {
            None
        } else {
            Some(d)
        }
    }

    /// Siguiente tile hacia la aldea siguiendo la ladera del campo de distancias.
    pub(crate) fn flow_next(&mut self, village: u16, x: f32, y: f32) -> Option<(f32, f32)> {
        let fi = self.flow_index(village)?;
        let w = self.w as i32;
        let h = self.h as i32;
        let (tx, ty) = (x as i32, y as i32);
        let dist = &self.extra.flows[fi].dist;
        let here = *dist.get((ty * w + tx) as usize)?;
        if here == u16::MAX || here == 0 {
            return None;
        }
        let mut best: Option<(u16, i32, i32)> = None;
        for (dx, dy) in DIRS8 {
            let (nx, ny) = (tx + dx, ty + dy);
            if nx < 0 || ny < 0 || nx >= w || ny >= h {
                continue;
            }
            let d = dist[(ny * w + nx) as usize];
            if d < here && best.map_or(true, |(b, _, _)| d < b) {
                best = Some((d, nx, ny));
            }
        }
        best.map(|(_, nx, ny)| (nx as f32 + 0.5, ny as f32 + 0.5))
    }
}
