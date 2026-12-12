use super::extra::*;
use super::*;

const EV_TREATY: u32 = 13;
/// 26 incursión aérea (a atacante, b aldea | civil<<24), 27 misil nuclear lanzado, 28 explosión, 29 leyes de guerra.
const EV_AIR: u32 = 26;
const EV_NUKE: u32 = 27;
const EV_BOOM: u32 = 28;
const EV_LAWS: u32 = 29;
const EV_SPACE: u32 = 30;
/// Ticks que tarda un misil en llegar a su objetivo.
pub(crate) const NUKE_FLIGHT: u32 = 160;
/// Alcance de un misil regional; más allá hace falta un intercontinental (tecnología espacial).
pub(crate) const ICBM_RANGE: f32 = 150.0;
/// Tratado de no agresión: kind 5, dura 6000 ticks.
pub(crate) const PACT: u8 = 5;
const PACT_LIFE: u32 = 6000;

impl World {
    pub(crate) fn add_infamy_pub(&mut self, k: usize, d: f32) {
        self.add_infamy(k, d);
    }

    fn add_infamy(&mut self, k: usize, d: f32) {
        if let Some(x) = self.extra.dev.get_mut(k) {
            x.infamy = (x.infamy + d).clamp(0.0, 100.0);
        }
    }

    /// Mata hasta `n` humanos de una aldea (solo soldados o solo civiles).
    pub(crate) fn kill_humans(&mut self, v: usize, n: u32, soldiers: bool) -> u32 {
        let mut killed = 0;
        for i in 0..self.home.len() {
            if killed >= n {
                break;
            }
            if self.home[i] as usize == v && (self.job[i] == 4) == soldiers && self.hp[i] > 0 {
                self.hp[i] = 0;
                self.dead.push(i as u32);
                killed += 1;
            }
        }
        killed
    }

    /// Cada 100 ticks: aviación, bombas, leyes de guerra, pactos de no agresión y radiación que se va.
    pub(crate) fn war2_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        let nk = self.kingdoms.len();
        let (mut any_av, mut any_atom) = (0u8, 0u8);
        for k in 0..nk {
            if !self.kingdoms[k].alive {
                continue;
            }
            let av = self.tech_lvl(k as u16, 5);
            let atom = self.tech_lvl(k as u16, 6);
            any_av = any_av.max(av);
            any_atom = any_atom.max(atom);
            // Fuerza aérea: aeródromos en las ciudades grandes.
            let cities = self.villages.iter().filter(|v| v.alive && v.kingdom as usize == k && v.level >= 2).count() as f32;
            let mut target = if av >= 1 { cities * (1.0 + av as f32) * 1.5 } else { 0.0 };
            if self.extra.kin[k].bankrupt_until > now {
                target *= 0.3;
            }
            let d = &mut self.extra.dev[k];
            d.air += (target - d.air) * 0.08;
            d.infamy *= 0.997;
            // Bombas: caras y lentas; hace falta tesoro y energía atómica.
            if atom >= 1 && d.nukes < 6 && self.extra.kin[k].treasury > 120.0 && now.wrapping_sub(self.extra.dev[k].last_nuke) > 3000 && self.rng.f32() < 0.15 {
                self.extra.kin[k].treasury -= 100.0;
                self.extra.dev[k].nukes += 1;
                self.extra.dev[k].last_nuke = now.max(1);
            }
        }
        self.laws_and_pacts(any_av, any_atom, now);
        self.air_and_nuclear_war(now);
        self.fallout_decay(now);
    }

    /// Firma de las leyes de guerra y de los pactos de no agresión.
    fn laws_and_pacts(&mut self, any_av: u8, any_atom: u8, now: u32) {
        let nk = self.kingdoms.len();
        for k in 0..nk {
            if !self.kingdoms[k].alive {
                continue;
            }
            let tr = self.extra.kin[k].leader_trait;
            let ch = self.extra.kin[k].character;
            // Justos, piadosos y mercantiles las firman antes; tiranos y belicistas casi nunca.
            let mut p = 0.06;
            p *= match tr {
                5 | 3 | 1 => 1.8,
                4 => 0.1,
                0 => 0.4,
                _ => 1.0,
            } * match ch {
                1 => 1.3,
                0 => 0.4,
                _ => 1.0,
            };
            if any_av >= 1 && self.extra.dev[k].signed & 1 == 0 && self.rng.f32() < p {
                self.extra.dev[k].signed |= 1;
                self.event(EV_LAWS, k as u32, 0);
                let signed = self.extra.dev.iter().filter(|d| d.signed & 1 != 0).count();
                if signed == 1 {
                    let text = format!("{} firma la primera Convención sobre la guerra: prohíbe bombardear civiles", self.kingdoms[k].name);
                    self.chron(7, text);
                }
            }
            if any_atom >= 1 && self.extra.dev[k].signed & 2 == 0 && self.rng.f32() < p * 1.3 {
                self.extra.dev[k].signed |= 2;
                self.event(EV_LAWS, k as u32, 1);
                let signed = self.extra.dev.iter().filter(|d| d.signed & 2 != 0).count();
                if signed == 1 {
                    let text = format!("{} firma el primer Tratado de no proliferación nuclear", self.kingdoms[k].name);
                    self.chron(7, text);
                }
            }
        }
        // Pactos de no agresión entre vecinos que se fían.
        for (a, b) in self.contacts.clone() {
            if !self.kingdoms[a as usize].alive || !self.kingdoms[b as usize].alive || self.at_war(a, b) || self.has_treaty(PACT, a, b, false) {
                continue;
            }
            if self.trust_of(a, b) > 20.0 && self.rng.f32() < 0.01 {
                self.extra.treaties.push(Treaty { a, b, kind: PACT, since: now });
                self.event(EV_TREATY, a as u32 | (b as u32) << 16, PACT as u32);
                self.add_trust(a, b, 6.0);
            }
        }
        // Caducan al cumplirse su plazo (o si uno de los dos reinos cae).
        let mut expired: Vec<(u16, u16)> = Vec::new();
        self.extra.treaties.retain(|t| {
            if t.kind == PACT && now.wrapping_sub(t.since) > PACT_LIFE {
                expired.push((t.a, t.b));
                return false;
            }
            true
        });
        for (a, b) in expired {
            if self.kingdoms[a as usize].alive && self.kingdoms[b as usize].alive {
                self.event(EV_TREATY, a as u32 | (b as u32) << 16, 7);
            }
        }
    }

    /// Un reino rompe su pacto de no agresión para atacar: traición que todos recuerdan.
    pub(crate) fn break_pact(&mut self, a: u16, b: u16) {
        self.extra.treaties.retain(|t| !(t.kind == PACT && ((t.a == a && t.b == b) || (t.a == b && t.b == a))));
        self.add_infamy(a as usize, 20.0);
        for c in 0..self.kingdoms.len() as u16 {
            if c != a && self.kingdoms[c as usize].alive {
                self.add_trust(c, a, -25.0);
            }
        }
        self.add_trust(a, b, -50.0);
        self.event(EV_TREATY, a as u32 | (b as u32) << 16, 6);
        let text = format!("{} rompe su pacto de no agresión con {}", self.kingdoms[a as usize].name, self.kingdoms[b as usize].name);
        self.chron(7, text);
    }

    fn air_and_nuclear_war(&mut self, now: u32) {
        let wars = self.wars.clone();
        for (a, b, _) in wars {
            for (s, o) in [(a, b), (b, a)] {
                if !self.kingdoms[s as usize].alive || !self.kingdoms[o as usize].alive {
                    continue;
                }
                let (air_s, air_o) = (self.extra.dev[s as usize].air, self.extra.dev[o as usize].air);
                // Incursión aérea: contra el frente o, a veces, contra una ciudad entera.
                if air_s > 3.0 && now.wrapping_sub(self.extra.dev[s as usize].last_air) > 500 && self.rng.f32() < 0.4 * (air_s / (air_s + air_o + 4.0)) {
                    self.extra.dev[s as usize].last_air = now.max(1);
                    self.air_raid(s, o);
                }
                // Bomba atómica: arma de desesperados y de tiranos.
                if self.extra.dev[s as usize].nukes >= 1 && self.tech_lvl(s, 6) >= 1 && self.silos_of(s) >= 1 {
                    let c = &self.extra.camp[s as usize];
                    let desperate = c.morale < 30.0 || self.kingdoms[s as usize].power < self.kingdoms[o as usize].power * 0.6;
                    let ruthless = matches!(self.extra.kin[s as usize].leader_trait, 4 | 0) || self.extra.kin[s as usize].character == 0;
                    let mut p = 0.02 * if desperate { 3.0 } else { 1.0 } * if ruthless { 1.8 } else { 0.6 };
                    if self.extra.dev[s as usize].signed & 2 != 0 {
                        p *= 0.2;
                    }
                    if self.missile_in_flight(s) || self.rng.f32() >= p {
                        continue;
                    }
                    self.launch_nuke(s, o);
                }
            }
        }
    }

    fn missile_in_flight(&self, k: u16) -> bool {
        self.extra.missiles.iter().any(|m| m.launcher == k)
    }

    /// Aviones de un reino que están en el aire ahora mismo.
    pub(crate) fn planes_out(&self, k: u16) -> u32 {
        self.extra.sorties.iter().filter(|s| s.k == k).map(|s| (s.n - s.lost) as u32).sum()
    }

    /// Bombardeo de `s` sobre `o`: sale una escuadrilla real desde una base aérea, vuela hasta el objetivo
    /// (militar o ciudad), lo bombardea si sobrevive a la defensa y regresa a la base.
    pub(crate) fn air_raid(&mut self, s: u16, o: u16) {
        let tr = self.extra.kin[s as usize].leader_trait;
        let civil_p = 0.2 * match tr {
            4 | 0 => 2.0,
            5 | 3 => 0.2,
            _ => 1.0,
        };
        let civil = self.rng.f32() < civil_p;
        let avail = self.extra.dev[s as usize].air - self.planes_out(s) as f32;
        if avail < 2.0 {
            return;
        }
        let mut best: Option<(usize, f32)> = None;
        for (i, v) in self.villages.iter().enumerate() {
            if !v.alive || v.kingdom != o {
                continue;
            }
            let score = if civil { v.pop as f32 } else { v.jobs[3] as f32 * 3.0 + self.extra.vdev[i].walls as f32 };
            if best.map_or(true, |(_, b)| score > b) {
                best = Some((i, score));
            }
        }
        let Some((t, _)) = best else { return };
        // Base aérea: la ciudad propia más cercana al objetivo (o la capital).
        let (tx, ty) = (self.villages[t].x, self.villages[t].y);
        let mut base: Option<(usize, f32)> = None;
        for (i, v) in self.villages.iter().enumerate() {
            if !v.alive || v.kingdom != s || v.level < 2 {
                continue;
            }
            let d = (v.x - tx).powi(2) + (v.y - ty).powi(2);
            if base.map_or(true, |(_, b)| d < b) {
                base = Some((i, d));
            }
        }
        let cap = self.kingdoms[s as usize].capital;
        let Some(base) = base.map(|b| b.0).or(if cap != NONE { Some(cap as usize) } else { None }) else { return };
        let n = ((avail * 0.5).floor() as u16).clamp(2, 30);
        let dist = ((self.villages[base].x - tx).powi(2) + (self.villages[base].y - ty).powi(2)).sqrt();
        // Velocidad de crucero: 1,3 tiles por tick; un tramo mínimo para que se aprecie el vuelo.
        let leg = ((dist / 1.3) as u32).max(45);
        let now = self.tick as u32;
        self.extra.sorties.push(Sortie { k: s, base: base as u16, target: t as u16, n, lost: 0, civil, start: now, arrive: now + leg, back: now + leg * 2 + 25, bombed: false });
        self.event(EV_AIR, s as u32, t as u32 | (civil as u32) << 24 | (n as u32).min(127) << 25);
    }

    /// Cada tick: las escuadrillas llegan al objetivo, sufren la defensa, sueltan sus bombas y aterrizan.
    pub(crate) fn sortie_tick(&mut self) {
        if self.extra.sorties.is_empty() {
            return;
        }
        let now = self.tick as u32;
        let mut i = 0;
        while i < self.extra.sorties.len() {
            let so = self.extra.sorties[i].clone();
            if !so.bombed && now >= so.arrive {
                self.extra.sorties[i].bombed = true;
                self.resolve_sortie(i);
            }
            if now >= so.back {
                self.extra.sorties.remove(i);
                continue;
            }
            i += 1;
        }
    }

    /// Llegada al objetivo: antiaéreos y cazas derriban aviones; los que quedan bombardean.
    fn resolve_sortie(&mut self, idx: usize) {
        let so = self.extra.sorties[idx].clone();
        let (s, t) = (so.k, so.target as usize);
        if t >= self.villages.len() || !self.villages[t].alive || !self.kingdoms[s as usize].alive {
            return;
        }
        let o = self.villages[t].kingdom;
        let air_o = self.extra.dev[o as usize].air;
        let air_s = self.extra.dev[s as usize].air.max(1.0);
        // Defensa: cazas del defensor y murallas (antiaéreos) del objetivo.
        let flak = 0.05 + 0.04 * self.extra.vdev[t].walls as f32;
        let p_lose = (air_o / (air_o + air_s * 2.0 + 8.0) * 0.5 + flak).clamp(0.02, 0.6);
        let mut lost = 0u16;
        for _ in 0..so.n {
            if self.rng.f32() < p_lose {
                lost += 1;
            }
        }
        lost = lost.min(so.n.saturating_sub(1));
        self.extra.sorties[idx].lost = lost;
        let d = &mut self.extra.dev[s as usize];
        d.air = (d.air - lost as f32).max(0.0);
        let alive = so.n - lost;
        let air_tech = 1.0 + 0.25 * self.tech_lvl(s, 5) as f32;
        let strength = (alive as f32 / 6.0 * air_tech).clamp(0.5, 3.0);
        self.bomb_village(s, o, t, so.civil, strength);
    }

    /// Daño de un bombardeo: casas, gente, murallas, ánimo y, a veces, un monumento; y sus consecuencias diplomáticas.
    fn bomb_village(&mut self, s: u16, o: u16, v: usize, civil: bool, strength: f32) {
        let (pop, houses) = (self.villages[v].pop, self.villages[v].houses);
        // Los edificios caen dejando escombros humeantes, y las bombas abren cráteres chamuscados por toda la zona.
        for _ in 0..((houses as f32 * 0.45 * strength).ceil() as u32).max(2) {
            self.damage_house(v);
        }
        let (vx, vy) = (self.villages[v].x, self.villages[v].y);
        let spread = 3.0 + (houses as f32).sqrt() * 0.9;
        for _ in 0..((1.0 * strength).ceil() as u32 + houses / 25).min(12) {
            let (a, r) = (self.rng.f32() * TAU, self.rng.f32().sqrt() * spread);
            let (cx, cy) = ((vx + a.cos() * r).clamp(1.0, self.w as f32 - 2.0), (vy + a.sin() * r).clamp(1.0, self.h as f32 - 2.0));
            self.add_ruin(cx as u16, cy as u16, 3);
        }
        // Un bombardeo masivo mata a buena parte de la ciudad: más si son civiles amontonados, algo menos si es un objetivo militar.
        let frac = ((0.22 * strength) * if civil { 1.25 } else { 0.8 }).clamp(0.05, 0.75);
        let n = ((pop as f32) * frac).ceil() as u32;
        self.kill_humans(v, n, !civil);
        self.extra.vdev[v].walls = self.extra.vdev[v].walls.saturating_sub(1);
        let h = &mut self.extra.vil[v].happiness;
        *h = (*h - if civil { 16.0 } else { 6.0 }).max(0.0);
        // Con suerte (o mala suerte) cae un monumento.
        if civil && self.rng.f32() < 0.3 {
            if let Some(idx) = self.houses.chunks_exact(4).position(|c| c[2] as usize == v && c[3] >= 3) {
                let c = [self.houses[idx * 4], self.houses[idx * 4 + 1], self.houses[idx * 4 + 3]];
                let size = building_size(c[2]);
                for dy in 0..size {
                    for dx in 0..size {
                        self.building[(c[1] as usize + dy) * self.w as usize + c[0] as usize + dx] = false;
                    }
                }
                self.houses.drain(idx * 4..idx * 4 + 4);
            }
        }
        if civil {
            let signed = self.extra.dev[s as usize].signed & 1 != 0;
            self.add_infamy(s as usize, if signed { 12.0 } else { 4.0 });
            self.add_grief(o, s, 25.0, 3);
            if signed {
                for c in 0..self.kingdoms.len() as u16 {
                    if c != s && self.kingdoms[c as usize].alive {
                        self.add_trust(c, s, -10.0);
                    }
                }
                self.extra.dev[s as usize].signed &= !1;
                self.event(EV_LAWS, s as u32, 2);
                let text = format!("{} viola la Convención y bombardea {}", self.kingdoms[s as usize].name, self.villages[v].name);
                self.chron(5, text);
            }
        }
    }

    /// Lanza una bomba atómica contra la capital o la ciudad más grande del enemigo.
    fn launch_nuke(&mut self, s: u16, o: u16) {
        let now = self.tick as u32;
        let cap = self.kingdoms[o as usize].capital;
        let target = if cap != NONE && self.villages[cap as usize].alive && self.rng.f32() < 0.6 {
            Some(cap as usize)
        } else {
            (0..self.villages.len()).filter(|&i| self.villages[i].alive && self.villages[i].kingdom == o).max_by_key(|&i| self.villages[i].pop)
        };
        let Some(t) = target else { return };
        // Sin tecnología espacial no hay misiles intercontinentales: solo alcanza blancos cercanos.
        if self.tech_lvl(s, 7) < 1 {
            let scap = self.kingdoms[s as usize].capital;
            if scap != NONE {
                let d = ((self.villages[scap as usize].x - self.villages[t].x).powi(2) + (self.villages[scap as usize].y - self.villages[t].y).powi(2)).sqrt();
                if d > ICBM_RANGE {
                    self.extra.dev[s as usize].nukes += 0;
                    return;
                }
            }
        }
        self.launch_at(s, t);
    }

    /// Lanza el misil de `s` contra la aldea `t`.
    fn launch_at(&mut self, s: u16, t: usize) {
        let now = self.tick as u32;
        let o = self.villages[t].kingdom;
        let scap = self.kingdoms[s as usize].capital;
        let (fx, fy) = if scap != NONE { (self.villages[scap as usize].x, self.villages[scap as usize].y) } else { (self.villages[t].x, self.villages[t].y) };
        let (tx, ty) = (self.villages[t].x, self.villages[t].y);
        let dist = ((fx - tx).powi(2) + (fy - ty).powi(2)).sqrt();
        let flight = if dist > ICBM_RANGE { ((dist * 0.9) as u32).max(NUKE_FLIGHT) } else { NUKE_FLIGHT };
        self.extra.dev[s as usize].nukes -= 1;
        self.extra.missiles.push(Missile { fx, fy, tx, ty, launcher: s, target_k: o, icbm: ((fx - tx).powi(2) + (fy - ty).powi(2)).sqrt() > ICBM_RANGE, start: now, arrive: now + flight });
        // Aviso: a = lanzador | objetivo << 16, b = coordenadas del blanco.
        self.event(EV_NUKE, s as u32 | (o as u32) << 16, tx as u32 | (ty as u32) << 16);
        let text = format!("{} lanza una bomba atómica contra {}", self.kingdoms[s as usize].name, self.villages[t].name);
        self.chron(5, text);
    }

    /// Cada tick: los misiles que llegan a su destino explotan.
    pub(crate) fn missile_tick(&mut self) {
        if self.extra.missiles.is_empty() {
            return;
        }
        let now = self.tick as u32;
        let mut arrived: Vec<Missile> = Vec::new();
        self.extra.missiles.retain(|m| {
            if now >= m.arrive {
                arrived.push(m.clone());
                false
            } else {
                true
            }
        });
        for m in arrived {
            // Defensa: escudo antimisil y satélites de alerta temprana; los intercontinentales son más difíciles de parar.
            let o = m.target_k as usize;
            let (shield, warn) = self.extra.dev.get(o).map_or((0.0, 0.0), |d| (d.shield, d.sats[1]));
            let p = ((shield * 0.9 + warn.min(4.0) * 0.06) * if m.icbm { 0.7 } else { 1.0 }).clamp(0.0, 0.95);
            if p > 0.0 && self.rng.f32() < p {
                let (ix, iy) = (m.fx + (m.tx - m.fx) * 0.72, m.fy + (m.ty - m.fy) * 0.72);
                self.event(EV_SPACE, m.target_k as u32 | (m.launcher as u32) << 16, ix as u32 | (iy as u32) << 16 | 1u32 << 31);
                self.add_infamy(m.launcher as usize, 25.0);
                for c in 0..self.kingdoms.len() as u16 {
                    if c != m.launcher && self.kingdoms[c as usize].alive {
                        self.add_trust(c, m.launcher, -30.0);
                    }
                }
                let text = format!("El escudo de {} intercepta el misil de {}", self.kingdoms[o].name, self.kingdoms[m.launcher as usize].name);
                self.chron(5, text);
                continue;
            }
            self.nuke_at(m.tx, m.ty, m.launcher);
        }
    }

    /// Explosión nuclear: arrasa todo en el radio, deja el terreno inhabitable y cubre de infamia a quien la lanzó.
    pub(crate) fn nuke_at(&mut self, cx: f32, cy: f32, launcher: u16) {
        self.ensure_extra();
        let r = 9.5f32;
        let w = self.w as i32;
        let h = self.h as i32;
        self.smite(cx, cy, r);
        // Edificios del radio.
        let mut kept = Vec::with_capacity(self.houses.len());
        let chunks: Vec<[u16; 4]> = self.houses.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
        for c in chunks {
            let (bx, by) = (c[0] as f32 + 1.0, c[1] as f32 + 1.0);
            if ((bx - cx).powi(2) + (by - cy).powi(2)).sqrt() <= r * 1.15 {
                let size = building_size(c[3]);
                for dy in 0..size {
                    for dx in 0..size {
                        self.building[(c[1] as usize + dy) * self.w as usize + c[0] as usize + dx] = false;
                    }
                }
                let vil = &mut self.villages[c[2] as usize];
                match c[3] {
                    1 => vil.hall = false,
                    0 => vil.houses = vil.houses.saturating_sub(1),
                    2 => {
                        if let Some(e) = self.extra.vil.get_mut(c[2] as usize) {
                            e.dock = u32::MAX;
                        }
                    }
                    _ => {}
                }
            } else {
                kept.extend_from_slice(&c);
            }
        }
        self.houses = kept;
        // Terreno: quemado y radiactivo.
        let (x0, x1) = (((cx - r * 1.8).floor() as i32).max(0), ((cx + r * 1.8).ceil() as i32).min(w - 1));
        let (y0, y1) = (((cy - r * 1.8).floor() as i32).max(0), ((cy + r * 1.8).ceil() as i32).min(h - 1));
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = (((x as f32 + 0.5) - cx).powi(2) + ((y as f32 + 0.5) - cy).powi(2)).sqrt();
                if d > r * 1.8 {
                    continue;
                }
                let idx = (y * w + x) as usize;
                if !walkable(self.tiles[idx]) && self.tiles[idx] != MOUNTAIN {
                    continue;
                }
                let intensity = if d <= r { 255.0 } else { 255.0 * 0.5 * (1.0 - (d - r) / (0.8 * r)) };
                let f = intensity.clamp(0.0, 255.0) as u8;
                if f > self.extra.fallout[idx] {
                    self.extra.fallout[idx] = f;
                }
                if d <= r * 1.15 {
                    if matches!(self.tiles[idx], GRASS | FOREST) {
                        self.tiles[idx] = SAND;
                        self.res_kind[idx] = R_NONE;
                        self.res_amt[idx] = 0;
                        self.res_max[idx] = 0;
                    }
                    self.field[idx] = 0;
                    if idx < self.extra.road.len() {
                        self.extra.road[idx] = 0;
                    }
                }
            }
        }
        self.extra.fallout_on = true;
        if launcher != NONE {
            self.extra.nukes_used += 1;
        }
        self.extra.tiles_version += 1;
        self.extra.road_version += 1;
        self.extra.flows.clear();
        // Aldeas cercanas: miedo, hambre y ruina.
        for v in 0..self.villages.len() {
            if !self.villages[v].alive {
                continue;
            }
            let d = ((self.villages[v].x - cx).powi(2) + (self.villages[v].y - cy).powi(2)).sqrt();
            if d <= r * 2.5 {
                self.extra.vil[v].happiness = (self.extra.vil[v].happiness - 35.0).max(0.0);
                self.villages[v].food *= 0.4;
            }
        }
        self.event(EV_BOOM, 1 | (launcher as u32) << 8, cx as u32 | (cy as u32) << 16);
        if launcher != NONE && (launcher as usize) < self.kingdoms.len() {
            let l = launcher as usize;
            let treaty = self.extra.dev[l].signed & 2 != 0;
            self.add_infamy(l, if treaty { 85.0 } else { 60.0 });
            if treaty {
                self.extra.dev[l].signed &= !2;
                self.event(EV_LAWS, launcher as u32, 3);
            }
            let e = &mut self.extra.kin[l];
            e.legit = (e.legit - 12.0).max(0.0);
            for c in 0..self.kingdoms.len() as u16 {
                if c == launcher || !self.kingdoms[c as usize].alive {
                    continue;
                }
                self.add_trust(c, launcher, -60.0);
                self.add_grief(c, launcher, 45.0, 3);
                // El mundo civilizado le cierra el comercio.
                if !self.has_treaty(3, c, launcher, true) && self.rng.f32() < 0.7 {
                    self.extra.treaties.push(Treaty { a: c, b: launcher, kind: 3, since: self.tick as u32 });
                    self.event(EV_TREATY, c as u32 | (launcher as u32) << 16, 3);
                }
            }
            let text = format!("La explosión nuclear de {} deja la región inhabitable: el mundo le da la espalda", self.kingdoms[l].name);
            self.chron(5, text);
        }
        for k in 0..self.kingdoms.len() {
            if self.kingdoms[k].alive {
                let near = self.villages.iter().any(|v| v.alive && v.kingdom as usize == k && ((v.x - cx).powi(2) + (v.y - cy).powi(2)).sqrt() <= r * 2.5);
                if near {
                    if let Some(c) = self.extra.camp.get_mut(k) {
                        c.morale = (c.morale - 40.0).max(0.0);
                    }
                    let e = &mut self.extra.kin[k];
                    e.legit = (e.legit - 15.0).max(0.0);
                    e.uprising = (e.uprising + 15.0).min(99.0);
                }
            }
        }
        self.update_kingdoms();
        self.rebuild_buffers();
    }

    /// Bombardeo convencional del jugador: explosión pequeña que arrasa lo que haya.
    pub(crate) fn air_strike_at(&mut self, cx: f32, cy: f32) {
        self.smite(cx, cy, 4.0);
        for _ in 0..3 {
            if let Some((v, d2)) = self.nearest_village(cx, cy) {
                if d2 < 36.0 {
                    self.damage_house(v as usize);
                }
            }
        }
        for _ in 0..1 {
            let (a, r) = (self.rng.f32() * TAU, self.rng.f32().sqrt() * 5.0);
            self.add_ruin((cx + a.cos() * r).clamp(1.0, self.w as f32 - 2.0) as u16, (cy + a.sin() * r).clamp(1.0, self.h as f32 - 2.0) as u16, 3);
        }
        self.event(EV_BOOM, 0, cx as u32 | (cy as u32) << 16);
    }

    /// La radiación baja despacio; el centro tarda siglos.
    fn fallout_decay(&mut self, now: u32) {
        if !self.extra.fallout_on {
            return;
        }
        let n = self.extra.fallout.len();
        let phase = (now / 100) as usize % 4;
        let mut any = false;
        let call = (now / 100) as usize;
        for idx in (phase..n).step_by(4) {
            let f = self.extra.fallout[idx];
            if f == 0 {
                continue;
            }
            any = true;
            if f <= 130 || (call + idx) % 6 == 0 {
                self.extra.fallout[idx] = f - 1;
            }
        }
        if !any {
            self.extra.fallout_on = false;
        }
        // Los mapas se repintan de vez en cuando para que la radiación se vea desvanecerse.
        if now % 12_000 < 100 {
            self.extra.tiles_version += 1;
        }
    }

    /// ¿Hay radiación peligrosa en ese tile?
    pub(crate) fn irradiated(&self, idx: usize) -> bool {
        self.extra.fallout_on && self.extra.fallout.get(idx).map_or(false, |&f| f > 60)
    }
}

#[wasm_bindgen]
impl World {
    /// El jugador ordena a un reino lanzar un misil nuclear contra una aldea. Devuelve: 0 lanzado, 1 sin la
    /// tecnología atómica, 2 objetivo no válido, 3 ya hay un misil suyo en vuelo.
    pub fn force_nuke(&mut self, launcher: u32, village: u32) -> u32 {
        self.ensure_extra();
        let (s, t) = (launcher as usize, village as usize);
        if s >= self.kingdoms.len() || !self.kingdoms[s].alive || self.tech_lvl(s as u16, 6) < 1 {
            return 1;
        }
        if t >= self.villages.len() || !self.villages[t].alive || self.villages[t].kingdom as usize == s {
            return 2;
        }
        if self.missile_in_flight(s as u16) {
            return 3;
        }
        // Un misil intercontinental exige tecnología espacial.
        let scap = self.kingdoms[s].capital;
        if scap != NONE && self.tech_lvl(s as u16, 7) < 1 {
            let d = ((self.villages[scap as usize].x - self.villages[t].x).powi(2) + (self.villages[scap as usize].y - self.villages[t].y).powi(2)).sqrt();
            if d > ICBM_RANGE {
                return 4;
            }
        }
        // Arsenal de emergencia: si no tenía bombas, las improvisa con su programa atómico.
        if self.extra.dev[s].nukes == 0 {
            self.extra.dev[s].nukes = 1;
        }
        let o = self.villages[t].kingdom;
        if !self.at_war(s as u16, o) {
            self.truces.retain(|x| !((x.0 == s as u16 && x.1 == o) || (x.0 == o && x.1 == s as u16)));
            if self.has_treaty(PACT, s as u16, o, false) {
                self.break_pact(s as u16, o);
            }
            self.declare(s as u16, o);
        }
        self.launch_at(s as u16, t);
        0
    }

    /// Igual, pero contra un país entero: el blanco es su capital.
    pub fn force_nuke_kingdom(&mut self, launcher: u32, target: u32) -> u32 {
        let k = target as usize;
        if k >= self.kingdoms.len() || !self.kingdoms[k].alive {
            return 2;
        }
        let cap = self.kingdoms[k].capital;
        let t = if cap != NONE && self.villages[cap as usize].alive {
            cap as usize
        } else {
            match (0..self.villages.len()).filter(|&i| self.villages[i].alive && self.villages[i].kingdom as usize == k).max_by_key(|&i| self.villages[i].pop) {
                Some(i) => i,
                None => return 2,
            }
        };
        self.force_nuke(launcher, t as u32)
    }

    /// Radiación por tile (1 byte por tile; 0 limpio).
    pub fn fallout_ptr(&self) -> *const u8 {
        self.extra.fallout.as_ptr()
    }

    pub fn fallout_len(&self) -> u32 {
        self.extra.fallout.len() as u32
    }

    /// Misiles en vuelo: [x origen, y origen, x destino, y destino, lanzador, progreso 0 a 1] por misil.
    pub fn missiles_info(&self) -> Vec<f32> {
        let now = self.tick as u32;
        let mut out = Vec::with_capacity(self.extra.missiles.len() * 7);
        for m in &self.extra.missiles {
            let p = (now.wrapping_sub(m.start) as f32 / (m.arrive - m.start).max(1) as f32).clamp(0.0, 1.0);
            out.extend_from_slice(&[m.fx, m.fy, m.tx, m.ty, m.launcher as f32, p, m.icbm as u32 as f32]);
        }
        out
    }

    /// Guerra moderna de un reino: [fuerza aérea, bombas, mala fama, leyes firmadas (bits), aviación, energía atómica, pactos].
    pub fn kingdom_war2(&self, id: u32) -> Vec<f32> {
        let k = id as u16;
        let Some(d) = self.extra.dev.get(id as usize) else { return Vec::new() };
        let pacts = self.extra.treaties.iter().filter(|t| t.kind == PACT && (t.a == k || t.b == k)).count();
        vec![d.air, d.nukes as f32, d.infamy, d.signed as f32, self.tech_lvl(k, 5) as f32, self.tech_lvl(k, 6) as f32, pacts as f32, self.planes_out(k) as f32]
    }

    /// Lanzamiento del jugador (poder divino): bomba atómica o bombardeo en un punto.
    pub fn drop_bomb(&mut self, x: f32, y: f32, nuclear: bool) {
        if nuclear {
            self.nuke_at(x, y, NONE);
        } else {
            self.air_strike_at(x, y);
        }
    }
}

#[wasm_bindgen]
impl World {
    /// Guerras activas: [reino a, reino b, tick de inicio] por guerra.
    pub fn wars_info(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.wars.len() * 3);
        for &(a, b, start) in &self.wars {
            out.extend_from_slice(&[a as f32, b as f32, start as f32]);
        }
        out
    }

    /// Nombre de la guerra entre dos reinos (vacío si no tiene).
    pub fn war_label(&self, a: u32, b: u32) -> String {
        let (a, b) = (a as u16, b as u16);
        self.extra.war_names.iter().find(|w| (w.0 == a && w.1 == b) || (w.0 == b && w.1 == a)).map(|w| w.2.clone()).filter(|n| n != "~").unwrap_or_default()
    }

    /// Tratados vigentes: [tipo, reino a, reino b, tick de firma] por tratado.
    pub fn treaties_info(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.extra.treaties.len() * 4);
        for t in &self.extra.treaties {
            out.extend_from_slice(&[t.kind as f32, t.a as f32, t.b as f32, t.since as f32]);
        }
        out
    }
}

#[wasm_bindgen]
impl World {
    /// Escuadrillas en vuelo, 12 valores cada una: [reino, x base, y base, x objetivo, y objetivo, aviones, derribados,
    /// civil (0/1), tick de salida, tick de llegada, tick de regreso, ya bombardeó (0/1)].
    pub fn sorties_info(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.extra.sorties.len() * 12);
        for s in &self.extra.sorties {
            let (b, t) = (&self.villages[s.base as usize], &self.villages[s.target as usize]);
            out.extend_from_slice(&[s.k as f32, b.x, b.y, t.x, t.y, s.n as f32, s.lost as f32, s.civil as u32 as f32, s.start as f32, s.arrive as f32, s.back as f32, s.bombed as u32 as f32]);
        }
        out
    }
}
