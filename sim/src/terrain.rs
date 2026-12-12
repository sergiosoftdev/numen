pub const DEEP: u8 = 0;
pub const WATER: u8 = 1;
pub const SAND: u8 = 2;
pub const GRASS: u8 = 3;
pub const FOREST: u8 = 4;
pub const MOUNTAIN: u8 = 5;

pub fn walkable(tile: u8) -> bool {
    matches!(tile, SAND | GRASS | FOREST)
}

pub fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(2_246_822_519));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0x00FF_FFFF) as f32 / 16_777_216.0
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn value_noise(x: f32, y: f32, seed: u32) -> f32 {
    let x0 = x.floor();
    let y0 = y.floor();
    let fx = smooth(x - x0);
    let fy = smooth(y - y0);
    let (ix, iy) = (x0 as i32, y0 as i32);
    let a = hash(ix, iy, seed);
    let b = hash(ix + 1, iy, seed);
    let c = hash(ix, iy + 1, seed);
    let d = hash(ix + 1, iy + 1, seed);
    let top = a + (b - a) * fx;
    let bottom = c + (d - c) * fx;
    top + (bottom - top) * fy
}

pub fn fbm(x: f32, y: f32, seed: u32, octaves: u32) -> f32 {
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0, 0.0);
    for o in 0..octaves {
        sum += value_noise(x * freq, y * freq, seed.wrapping_add(o * 101)) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / norm
}

/// Centros de continente (x, y, radio) en unidades de tile. Varios continentes de tamaños distintos,
/// separados por mar, colocados por rechazo con semilla.
fn continents(w: u32, h: u32, seed: u32) -> Vec<(f32, f32, f32)> {
    let m = w.min(h) as f32;
    let want = (3 + (m / 512.0) as usize * 2).min(9);
    let mut out: Vec<(f32, f32, f32)> = Vec::new();
    for i in 0..want {
        let r = m * (0.14 + 0.14 * hash(i as i32, 1, seed ^ 0x51ED));
        for t in 0..60 {
            let x = w as f32 * (0.12 + 0.76 * hash(i as i32, 100 + t, seed ^ 0xC0DE));
            let y = h as f32 * (0.12 + 0.76 * hash(i as i32, 200 + t, seed ^ 0xBEEF));
            let ok = out.iter().all(|&(cx, cy, cr)| ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() > (r + cr) * 0.95);
            if ok || t == 59 {
                if ok {
                    out.push((x, y, r));
                }
                break;
            }
        }
    }
    out
}

pub const B_TEMPERATE: u8 = 0;
pub const B_DESERT: u8 = 1;
pub const B_TUNDRA: u8 = 2;
pub const B_SNOW: u8 = 3;
pub const B_JUNGLE: u8 = 4;

/// Bioma de un punto: la temperatura baja hacia los polos (arriba y abajo del mapa) y la humedad
/// reparte desiertos, selvas y bosques. Es una función pura de la posición y la semilla.
pub fn biome_at(x: f32, y: f32, w: u32, h: u32, seed: u32) -> u8 {
    let lat = ((y / h as f32) * 2.0 - 1.0).abs();
    let n = fbm(x / 170.0 + 40.0, y / 170.0 + 40.0, seed ^ 0x4242, 3);
    let temp = 1.0 - lat.powf(1.5) * 1.05 + (n - 0.5) * 0.4;
    let moist = fbm(x / 120.0 + 800.0, y / 120.0 + 800.0, seed ^ 0x9191, 3);
    let _ = w;
    if temp < 0.2 {
        B_SNOW
    } else if temp < 0.34 {
        B_TUNDRA
    } else if temp > 0.56 && moist < 0.45 {
        B_DESERT
    } else if temp > 0.6 && moist > 0.53 {
        B_JUNGLE
    } else {
        B_TEMPERATE
    }
}

/// Biomas de todo el mapa (muestreados cada 2 tiles: varían despacio).
pub fn biomes(w: u32, h: u32, seed: u32) -> Vec<u8> {
    let mut out = vec![0u8; (w * h) as usize];
    for by in (0..h).step_by(2) {
        for bx in (0..w).step_by(2) {
            let b = biome_at(bx as f32 + 1.0, by as f32 + 1.0, w, h, seed);
            for y in by..(by + 2).min(h) {
                for x in bx..(bx + 2).min(w) {
                    out[(y * w + x) as usize] = b;
                }
            }
        }
    }
    out
}

/// Mundo procedural: varios continentes de borde irregular (dominio deformado), islas sueltas, cordilleras
/// largas en lugar de manchas de roca, y bosques según la humedad.
pub fn generate(w: u32, h: u32, seed: u32) -> Vec<u8> {
    generate_world(w, h, seed).0
}

/// Terreno y ríos (índices de tile). Los ríos nacen en las alturas y bajan hasta el mar; si se atascan en
/// una hondonada dejan un lago.
pub fn generate_world(w: u32, h: u32, seed: u32) -> (Vec<u8>, Vec<u32>) {
    let mut tiles = vec![DEEP; (w * h) as usize];
    let mut heights = vec![0f32; (w * h) as usize];
    let bio = biomes(w, h, seed);
    let cs = continents(w, h, seed);
    let m = w.min(h) as f32;
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32, y as f32);
            // Deformación del dominio: costas con bahías y penínsulas.
            let wx = fx + (fbm(fx / 110.0, fy / 110.0, seed ^ 0x1111, 4) - 0.5) * m * 0.22;
            let wy = fy + (fbm(fx / 110.0 + 70.0, fy / 110.0 + 70.0, seed ^ 0x2222, 4) - 0.5) * m * 0.22;
            let mut cf = 0.0f32;
            for &(cx, cy, r) in &cs {
                let d = ((wx - cx).powi(2) + (wy - cy).powi(2)).sqrt() / r;
                cf = cf.max(1.0 - d);
            }
            let detail = fbm(fx / 48.0, fy / 48.0, seed, 5);
            let isl = (fbm(fx / 60.0 + 900.0, fy / 60.0 + 900.0, seed ^ 0x3333, 3) - 0.64).max(0.0) * 1.6;
            let height = 0.21 + cf.max(0.0) * 0.6 + (detail - 0.5) * 0.4 + isl;
            let moisture = fbm(fx / 40.0 + 500.0, fy / 40.0 + 500.0, seed ^ 0xA5A5, 4);
            // Cordilleras: crestas finas y largas, sólo tierra adentro.
            let ridge = 1.0 - (2.0 * fbm(fx / 130.0 + 300.0, fy / 130.0 + 300.0, seed ^ 0x7777, 4) - 1.0).abs();
            heights[(y * w + x) as usize] = height;
            let b = bio[(y * w + x) as usize];
            let tile = if height < 0.30 {
                DEEP
            } else if height < 0.38 {
                WATER
            } else if height < 0.42 {
                SAND
            } else if (height > 0.50 && ridge > 0.9) || height > 0.86 {
                MOUNTAIN
            } else if moisture > 0.5 {                FOREST
            } else {
                GRASS
            };
            tiles[(y * w + x) as usize] = tile;
        }
    }
    let rivers = carve_rivers(&mut tiles, &heights, w, h, seed);
    (tiles, rivers)
}

fn carve_rivers(tiles: &mut [u8], heights: &[f32], w: u32, h: u32, seed: u32) -> Vec<u32> {
    let count = ((w as usize * h as usize) / 16_000).clamp(6, 400);
    let mut mark = vec![false; tiles.len()];
    let mut out: Vec<u32> = Vec::new();
    for k in 0..count {
        // Nacimiento: un punto alto cualquiera (varios intentos).
        let mut src = None;
        for t in 0..40 {
            let x = (hash(k as i32, 300 + t, seed ^ 0x5151) * w as f32) as u32;
            let y = (hash(k as i32, 400 + t, seed ^ 0x6161) * h as f32) as u32;
            let i = (y * w + x) as usize;
            if heights[i] > 0.56 && !matches!(tiles[i], DEEP | WATER) {
                src = Some((x as i32, y as i32));
                break;
            }
        }
        let Some((mut x, mut y)) = src else { continue };
        let mut recent: Vec<usize> = Vec::new();
        let mut climb = 0;
        for step in 0..4000 {
            let i = (y as u32 * w + x as u32) as usize;
            if matches!(tiles[i], DEEP | WATER) {
                break;
            }
            if !mark[i] {
                mark[i] = true;
                out.push(i as u32);
            }
            recent.push(i);
            if recent.len() > 48 {
                recent.remove(0);
            }
            // Vecino más bajo (con un poco de ruido para que serpentee).
            let mut best: Option<(i32, i32, f32)> = None;
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let ni = (ny as u32 * w + nx as u32) as usize;
                if recent.contains(&ni) {
                    continue;
                }
                let wob = (hash(nx, ny, seed ^ step as u32 ^ 0x77) - 0.5) * 0.004;
                let v = heights[ni] + wob;
                if best.map_or(true, |b| v < b.2) {
                    best = Some((nx, ny, v));
                }
            }
            match best {
                Some((nx, ny, v)) if v <= heights[i] + 0.004 || climb < 120 => {
                    if v > heights[i] + 0.004 {
                        climb += 1;
                    }
                    x = nx;
                    y = ny;
                }
                _ => {
                    // Hondonada: el agua se acumula y forma un lago.
                    let r = 2 + (hash(x, y, seed) * 3.0) as i32;
                    for dy in -r..=r {
                        for dx in -r..=r {
                            let (nx, ny) = (x + dx, y + dy);
                            if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 && dx * dx + dy * dy <= r * r + 1 {
                                let ni = (ny as u32 * w + nx as u32) as usize;
                                if !matches!(tiles[ni], DEEP | WATER) {
                                    tiles[ni] = WATER;
                                }
                            }
                        }
                    }
                    break;
                }
            }
        }
    }
    out.retain(|&i| !matches!(tiles[i as usize], DEEP | WATER));
    out.sort_unstable();
    out
}

// ---- Recursos del suelo ----

pub const R_NONE: u8 = 0;
pub const R_WOOD: u8 = 1;
pub const R_STONE: u8 = 2;
pub const R_COPPER: u8 = 3;
pub const R_IRON: u8 = 4;
pub const R_COAL: u8 = 5;

pub struct Resources {
    pub kind: Vec<u8>,
    pub amt: Vec<u8>,
    pub max: Vec<u8>,
}

fn near_mountain(tiles: &[u8], w: u32, h: u32, x: u32, y: u32, r: i32) -> bool {
    for dy in -r..=r {
        for dx in -r..=r {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                continue;
            }
            if tiles[(ny as u32 * w + nx as u32) as usize] == MOUNTAIN {
                return true;
            }
        }
    }
    false
}

/// Madera en bosques, piedra y vetas de metal en montañas (vetas agrupadas por ruido),
/// afloramientos de piedra al pie de las montañas.
pub fn generate_resources(tiles: &[u8], w: u32, h: u32, seed: u32) -> Resources {
    let n = (w * h) as usize;
    let mut r = Resources { kind: vec![R_NONE; n], amt: vec![0; n], max: vec![0; n] };
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let (fx, fy) = (x as f32, y as f32);
            let (kind, max) = match tiles[i] {
                FOREST => (R_WOOD, 6),
                MOUNTAIN => {
                    if fbm(fx / 9.0 + 300.0, fy / 9.0, seed ^ 0x2222, 3) > 0.64 {
                        (R_IRON, 20)
                    } else if fbm(fx / 9.0, fy / 9.0 + 100.0, seed ^ 0x1111, 3) > 0.62 {
                        (R_COPPER, 24)
                    } else if fbm(fx / 9.0 + 700.0, fy / 9.0 + 700.0, seed ^ 0x3333, 3) > 0.62 {
                        (R_COAL, 24)
                    } else {
                        (R_STONE, 30)
                    }
                }
                // Roca suelta: poco frecuente y al azar; algo más cerca de las montañas, nunca en fila.
                GRASS
                    if {
                        let hv = hash(x as i32, y as i32, seed ^ 0x55);
                        hv < 0.035 && (hv < 0.009 || near_mountain(tiles, w, h, x, y, 4))
                    } =>
                {
                    (R_STONE, 8)
                }
                _ => (R_NONE, 0),
            };
            r.kind[i] = kind;
            r.max[i] = max;
            r.amt[i] = if kind == R_WOOD {
                3 + (hash(x as i32, y as i32, seed ^ 0x77) * 4.0) as u8
            } else if kind == R_STONE && tiles[i] != MOUNTAIN {
                3 + (hash(x as i32, y as i32, seed ^ 0x99) * 6.0) as u8
            } else {
                max
            };
        }
    }
    r
}

/// Factor de coste por tile (0,45 a 2,0): ruido de baja frecuencia que deforma el territorio
/// en lóbulos y brazos, para que las ciudades no crezcan como círculos.
pub fn generate_cost_noise(w: u32, h: u32, seed: u32) -> Vec<f32> {
    let mut v = vec![1.0; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let n = fbm(x as f32 / 4.5 + 900.0, y as f32 / 4.5 + 900.0, seed ^ 0x0BAD, 3);
            v[(y * w + x) as usize] = (0.5 + 2.4 * (n - 0.3)).clamp(0.45, 2.0);
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continent_has_land_and_sea() {
        let t = generate(256, 256, 7);
        let land = t.iter().filter(|&&x| walkable(x)).count() as f32 / t.len() as f32;
        let mountain = t.iter().filter(|&&x| x == MOUNTAIN).count() as f32 / t.len() as f32;
        println!("land {land:.2} mountain {mountain:.2}");
        assert!((0.2..0.8).contains(&land), "land {land}");
        assert!(mountain < 0.25, "mountain {mountain}");
    }

    #[test]
    fn resources_exist_for_every_kind() {
        let t = generate(512, 512, 42);
        let r = generate_resources(&t, 512, 512, 42);
        let count = |k: u8| r.kind.iter().filter(|&&x| x == k).count();
        println!(
            "madera {} piedra {} cobre {} hierro {} carbon {}",
            count(R_WOOD),
            count(R_STONE),
            count(R_COPPER),
            count(R_IRON),
            count(R_COAL)
        );
        for k in [R_WOOD, R_STONE, R_COPPER, R_IRON, R_COAL] {
            assert!(count(k) > 50, "faltan recursos del tipo {k}");
        }
    }

    #[test]
    fn same_seed_same_world() {
        assert_eq!(generate(64, 64, 3), generate(64, 64, 3));
    }
}

#[cfg(test)]
mod shape_probe {
    use super::*;
    #[test]
    #[ignore]
    fn probe() {
        for (n, s) in [(256u32, 7u32), (512, 42), (1024, 3), (2048, 5)] {
            let t0 = std::time::Instant::now();
            let (t, rv) = generate_world(n, n, s);
            let bio = biomes(n, n, s);
            let el = t0.elapsed();
            let f = |p: &dyn Fn(u8) -> bool| t.iter().filter(|&&x| p(x)).count() as f32 / t.len() as f32;
            println!("{n}: land {:.2} mountain {:.3} forest {:.2} rios {} {:?}", f(&|x| walkable(x)), f(&|x| x == MOUNTAIN), f(&|x| x == FOREST), rv.len(), el);
            if n == 1024 {
                let mut isr = vec![false; t.len()];
                for &i in &rv { isr[i as usize] = true; }
                let mut o = format!("P6 {n} {n} 255\n").into_bytes();
                for (i, &x) in t.iter().enumerate() {
                    let c: [u8; 3] = if isr[i] { [60, 130, 220] } else { match x {
                        0 => [10, 30, 80], 1 => [30, 80, 150],
                        5 => [130, 130, 140],
                        _ => match bio[i] { 1 => [215, 190, 120], 2 => [150, 160, 120], 3 => [235, 240, 245], 4 => [30, 130, 60], _ => if x == 4 { [50, 120, 50] } else if x == 2 { [200, 180, 120] } else { [110, 170, 60] } },
                    } };
                    o.extend_from_slice(&c);
                }
                std::fs::write("/tmp/numen_map.ppm", o).unwrap();
            }
        }
    }
}
