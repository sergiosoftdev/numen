use super::ext2::Siege;
use super::*;

const EV_CONFLICT: u32 = 17;
/// Motivos nuevos del aviso de conflicto: 28 una aldea se rinde por hambre, 29 un ejército se retira.
pub(crate) const R_SIEGE_FALL: u8 = 28;
pub(crate) const R_RETREAT: u8 = 29;

impl World {
    /// Anota (o refresca) el asedio de una aldea por un reino enemigo. Lo llama el pulso económico cuando hay sitiadores.
    pub(crate) fn note_siege(&mut self, v: usize, by: u16) {
        let now = self.tick as u32;
        if let Some(s) = self.extra.x2.war3.sieges.iter_mut().find(|s| s.v as usize == v && s.by == by) {
            s.last = now;
            return;
        }
        if self.extra.x2.war3.sieges.len() < 600 {
            self.extra.x2.war3.sieges.push(Siege { v: v as u16, by, start: now, last: now });
        }
    }

    /// Cada 100 ticks: asedios que estrangulan (sin comida la aldea se rinde), repliegues de ejércitos hundidos y refuerzos.
    pub(crate) fn war3_tick(&mut self) {
        self.ensure_extra();
        let now = self.tick as u32;
        // Asedios: sin sitiadores durante un rato, se levantan; con ellos, la aldea pasa hambre y acaba rindiéndose.
        let mut i = 0;
        let mut falls: Vec<(usize, u16)> = Vec::new();
        while i < self.extra.x2.war3.sieges.len() {
            let s = self.extra.x2.war3.sieges[i].clone();
            let v = s.v as usize;
            let alive = v < self.villages.len() && self.villages[v].alive && self.villages[v].kingdom != s.by && self.at_war(s.by, self.villages[v].kingdom);
            if !alive || now.wrapping_sub(s.last) > 400 {
                self.extra.x2.war3.sieges.swap_remove(i);
                continue;
            }
            let dur = now.wrapping_sub(s.start);
            // Cerco: se corta el suministro y la gente enferma de hambre.
            let vil = &mut self.villages[v];
            vil.food *= 0.9;
            let h = &mut self.extra.vil[v].happiness;
            *h = (*h - 2.0).max(0.0);
            if dur > 900 && vil.food < vil.capacity * 0.05 + 2.0 && vil.jobs[3] < 40 {
                falls.push((v, s.by));
                self.extra.x2.war3.sieges.swap_remove(i);
                continue;
            }
            i += 1;
        }
        for (v, by) in falls {
            if !self.villages[v].alive || self.villages[v].kingdom == by {
                continue;
            }
            let old = self.villages[v].kingdom;
            let text = format!("{} se rinde por hambre ante {} tras un largo asedio", self.villages[v].name, self.kingdoms[by as usize].name);
            self.conquer(v, by, 8);
            self.chron(4, text);
            self.event(EV_CONFLICT, by as u32, R_SIEGE_FALL as u32 | (old as u32) << 8);
        }
        // Retirada y refuerzos.
        self.extra.x2.war3.retreat.retain(|r| r.1 > now);
        for k in 0..self.kingdoms.len() {
            if !self.kingdoms[k].alive {
                continue;
            }
            let ku = k as u16;
            let foe = self.wars.iter().find_map(|w| if w.0 == ku { Some(w.1) } else if w.1 == ku { Some(w.0) } else { None });
            let Some(foe) = foe else {
                // En paz las levas vuelven a lo normal.
                let d = &mut self.extra.dev[k];
                d.draft_mult += (1.0 - d.draft_mult) * 0.1;
                continue;
            };
            let morale = self.extra.camp[k].morale;
            let retreating = self.extra.x2.war3.retreat.iter().any(|r| r.0 == ku);
            if self.extra.player != Some(ku) {
                // Un ejército hundido se repliega a sus pueblos hasta recomponerse.
                if morale < 22.0 && !retreating {
                    self.extra.x2.war3.retreat.push((ku, now + 1500));
                    let exposed = (0..self.villages.len()).filter(|&i| self.villages[i].alive && self.villages[i].kingdom == ku).min_by(|&a, &b| {
                        let da = self.foe_dist(a, foe);
                        let db = self.foe_dist(b, foe);
                        da.partial_cmp(&db).unwrap()
                    });
                    if let Some(t) = exposed {
                        let c = &mut self.extra.camp[k];
                        c.strat = super::strategy::S_DEFEND;
                        c.target = t as u16;
                        c.since = now.max(1);
                    }
                    self.event(EV_CONFLICT, k as u32, R_RETREAT as u32 | (foe as u32) << 8);
                }
                // Refuerzos: si el ejército se queda en cuadro se llama a más gente a filas.
                let ratio = self.soldiers_of(ku) as f32 / (self.kingdoms[k].pop as f32).max(1.0);
                let d = &mut self.extra.dev[k];
                if ratio < 0.07 {
                    d.draft_mult = (d.draft_mult + 0.12).min(1.9);
                } else if ratio > 0.2 {
                    d.draft_mult = (d.draft_mult - 0.05).max(1.0);
                }
            }
        }
    }

    /// Distancia de una aldea propia a la aldea enemiga más cercana de un reino.
    fn foe_dist(&self, v: usize, foe: u16) -> f32 {
        let (x, y) = (self.villages[v].x, self.villages[v].y);
        self.villages.iter().filter(|o| o.alive && o.kingdom == foe).map(|o| (o.x - x).powi(2) + (o.y - y).powi(2)).fold(f32::MAX, f32::min)
    }
}

#[wasm_bindgen]
impl World {
    /// Líneas del frente: [reino a, reino b, x a, y a, x b, y b, asediada (0/1)] por cada par de aldeas enfrentadas (las más cercanas de cada guerra).
    pub fn fronts_info(&self) -> Vec<f32> {
        let mut out = Vec::new();
        for &(a, b, _) in &self.wars {
            let va: Vec<usize> = (0..self.villages.len()).filter(|&i| self.villages[i].alive && self.villages[i].kingdom == a).collect();
            let vb: Vec<usize> = (0..self.villages.len()).filter(|&i| self.villages[i].alive && self.villages[i].kingdom == b).collect();
            let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
            for &i in &va {
                // La aldea enemiga más cercana a cada aldea (solo si queda a tiro de marcha).
                let mut best: Option<(f32, usize)> = None;
                for &j in &vb {
                    let d = (self.villages[i].x - self.villages[j].x).powi(2) + (self.villages[i].y - self.villages[j].y).powi(2);
                    if best.map_or(true, |x| d < x.0) {
                        best = Some((d, j));
                    }
                }
                if let Some((d, j)) = best {
                    if d < 90.0 * 90.0 {
                        pairs.push((d, i, j));
                    }
                }
            }
            pairs.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
            for &(_, i, j) in pairs.iter().take(6) {
                let sieged = self.extra.x2.war3.sieges.iter().any(|s| (s.v as usize == i && s.by == b) || (s.v as usize == j && s.by == a));
                out.extend_from_slice(&[a as f32, b as f32, self.villages[i].x, self.villages[i].y, self.villages[j].x, self.villages[j].y, sieged as u32 as f32]);
            }
        }
        out
    }

    /// Reinos que se repliegan ahora mismo (ids).
    pub fn retreating_kingdoms(&self) -> Vec<u32> {
        self.extra.x2.war3.retreat.iter().map(|r| r.0 as u32).collect()
    }
}
