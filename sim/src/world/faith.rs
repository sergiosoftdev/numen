use super::*;

impl World {
    /// La fe del jugador crece con la población que hay en el mundo; las religiones se asientan y se extienden.
    pub(crate) fn faith_tick(&mut self) {
        self.ensure_extra();
        let pop = self.wait.len() as f32;
        self.extra.faith = (self.extra.faith + pop.sqrt() * 0.006).min(999.0);
        // Cada aldea adopta la religión de su reino la primera vez; las conquistadas conservan la suya y, si están contentas, se convierten poco a poco.
        for v in 0..self.villages.len() {
            if !self.villages[v].alive {
                continue;
            }
            let k = self.villages[v].kingdom as usize;
            let official = self.extra.kin[k].religion;
            let ex = &mut self.extra.vil[v];
            if ex.rel == 255 {
                ex.rel = official;
            } else if ex.rel != official && ex.happiness > 50.0 && self.rng.f32() < if official % 8 == 6 { 0.03 } else { 0.01 } {
                self.extra.vil[v].rel = official;
            }
        }
    }
}

#[wasm_bindgen]
impl World {
    pub fn faith(&self) -> f32 {
        self.extra.faith
    }

    /// Gasta fe si hay suficiente.
    pub fn spend_faith(&mut self, cost: f32) -> bool {
        if self.extra.faith >= cost {
            self.extra.faith -= cost;
            true
        } else {
            false
        }
    }

    /// Milagro de lluvia: acaba con la sequía y trae agua.
    pub fn miracle_rain(&mut self) {
        self.drought = 0;
        self.rain_target = 1.3;
        self.rain = self.rain.max(1.0);
    }

    /// Bendición: la aldea más cercana recibe comida y contento. Devuelve si había alguna.
    pub fn bless(&mut self, x: f32, y: f32) -> bool {
        self.ensure_extra();
        let Some((v, d2)) = self.nearest_village(x, y) else { return false };
        if d2 > 14.0 * 14.0 {
            return false;
        }
        let v = v as usize;
        let cap = self.villages[v].capacity;
        self.villages[v].food = (self.villages[v].food + cap * 1.5).min(cap * 3.0 + 20.0);
        let ex = &mut self.extra.vil[v];
        ex.happiness = (ex.happiness + 25.0).min(100.0);
        ex.unrest = 0;
        true
    }

    /// Religión de un reino y de una aldea.
    pub fn religion_of_kingdom(&self, id: u32) -> i32 {
        self.extra.kin.get(id as usize).map_or(-1, |k| k.religion as i32)
    }

    pub fn religion_of_village(&self, id: u32) -> i32 {
        match self.extra.vil.get(id as usize) {
            Some(e) if e.rel != 255 => e.rel as i32,
            _ => -1,
        }
    }
}
