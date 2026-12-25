//! Jugar una sala con un guion de decisiones, como lo haría una persona.
//!
//! Cada línea es `teclas condición`: se mantienen las teclas hasta que se
//! cumple la condición. Teclas: `L R U D` (dirección), `J` (salto; se pulsa
//! si no venía ya mantenido), `X` (golpe, pulsado al empezar la línea) y `-`
//! (nada). Condiciones: segundos (`0.25`), posición en tiles (`x>20.5`,
//! `y<10`; x es el centro y y los pies), `suelo`, `cima` (deja de subir),
//! `golpe` (el golpe conecta), `cuelga` y `bicho<2` (distancia horizontal al
//! enemigo despierto más cercano, en tiles). `#` comenta.
//!
//! Con reacción > 0, cada cambio de línea llega tarde un tiempo al azar
//! entre 0 y ese máximo: el porcentaje de partidas ganadas mide el margen
//! que la sala deja a un jugador.

use crock_sim::{Input, SIM_HZ, SimEvent, TILE, TileMap, Tuning, World, step};

/// Tiempo máximo esperando una condición antes de dar la partida por atascada.
const TIMEOUT: u32 = 6 * SIM_HZ;

#[derive(Clone, Copy, Debug)]
enum Until {
    Ticks(u32),
    /// Eje (0 = x, 1 = y), `true` si espera a superar el valor.
    Pos(u8, bool, f32),
    Ground,
    Apex,
    Hit,
    Hang,
    /// Distancia horizontal (tiles) al enemigo peligroso más cercano.
    Enemy(f32),
}

#[derive(Clone, Debug)]
pub struct Line {
    n: usize,
    text: String,
    x: i8,
    y: i8,
    jump: bool,
    strike: bool,
    until: Until,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    Win,
    /// Muerte en (x, y) tiles durante la línea del guion.
    Dead(f32, f32, usize),
    Stuck(usize),
    /// Se acabó el guion sin llegar a la salida.
    Over,
}

pub fn parse(src: &str) -> Result<Vec<Line>, String> {
    let mut out = Vec::new();
    for (i, raw) in src.lines().enumerate() {
        let text = raw.split('#').next().unwrap_or("").trim();
        if text.is_empty() {
            continue;
        }
        let err = |m: &str| format!("línea {}: {m}: {text}", i + 1);
        let (keys, cond) = text
            .split_once(char::is_whitespace)
            .ok_or_else(|| err("falta la condición"))?;
        if let Some(c) = keys.chars().find(|c| !"LRUDJX-".contains(*c)) {
            return Err(err(&format!("tecla desconocida {c}")));
        }
        let has = |c| keys.contains(c) as i8;
        let cond = cond.trim();
        let num = |s: &str| s.parse::<f32>().map_err(|_| err("número no válido"));
        let until = match cond {
            "suelo" => Until::Ground,
            "cima" => Until::Apex,
            "golpe" => Until::Hit,
            "cuelga" => Until::Hang,
            _ if cond.starts_with("bicho<") => Until::Enemy(num(&cond["bicho<".len()..])?),
            _ => match (cond.get(..2), cond.get(2..)) {
                (Some(op @ ("x>" | "x<" | "y>" | "y<")), Some(v)) => {
                    Until::Pos(op.starts_with('y') as u8, op.ends_with('>'), num(v)?)
                }
                _ => Until::Ticks(crock_sim::secs_to_ticks(num(cond)?)),
            },
        };
        out.push(Line {
            n: i + 1,
            text: text.to_string(),
            x: has('R') - has('L'),
            y: has('D') - has('U'),
            jump: has('J') > 0,
            strike: has('X') > 0,
            until,
        });
    }
    Ok(out)
}

/// Centro en x y pies en y, en tiles.
fn tiles(w: &World) -> (f32, f32) {
    let (x, y) = w.player.exact_pos();
    let t = TILE as f32;
    (
        (x + crock_sim::Player::W as f32 / 2.0) / t,
        (y + crock_sim::Player::H as f32) / t,
    )
}

/// Generador pequeño y determinista (xorshift).
fn rnd(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

/// Juega el guion. Devuelve cómo acaba y las entradas usadas.
pub fn run(
    map: TileMap,
    tuning: Tuning,
    script: &[Line],
    react: u32,
    mut seed: u64,
    verbose: bool,
) -> (End, Vec<Input>) {
    let mut w = World::new(map, tuning);
    w.events.clear();
    let mut inputs = Vec::new();
    let mut held = false;
    for l in script {
        let mut first = true;
        let mut hit = false;
        let mut elapsed = 0;
        // Retraso que queda una vez cumplida la condición.
        let mut late: Option<u32> = None;
        loop {
            let input = Input {
                x: l.x,
                y: l.y,
                jump_held: l.jump,
                jump_pressed: first && l.jump && !held,
                strike_pressed: first && l.strike,
                aim_x: l.x,
                aim_y: l.y,
            };
            first = false;
            inputs.push(input);
            // La muerte reinicia la sala en el mismo tick: hay que mirar antes.
            let before = tiles(&w);
            step(&mut w, &input);
            elapsed += 1;
            for e in std::mem::take(&mut w.events) {
                if verbose && !matches!(e, SimEvent::Respawn) {
                    let t = inputs.len() as f32 / SIM_HZ as f32;
                    println!("{t:6.2}s        · {e:?}");
                }
                match e {
                    SimEvent::Death { .. } => return (End::Dead(before.0, before.1, l.n), inputs),
                    SimEvent::RoomEnter { .. } => return (End::Win, inputs),
                    SimEvent::Strike { .. } => hit = true,
                    _ => {}
                }
            }
            let (x, y) = tiles(&w);
            if late.is_none() {
                let met = match l.until {
                    Until::Ticks(n) => elapsed >= n,
                    Until::Pos(axis, above, v) => {
                        let p = if axis == 0 { x } else { y };
                        if above { p > v } else { p < v }
                    }
                    // El primer tick aún puede estar en el suelo del que se salta.
                    Until::Ground => elapsed > 2 && w.player.on_ground,
                    Until::Apex => elapsed > 2 && w.hitstop == 0 && w.player.vel.1 >= 0.0,
                    Until::Hit => hit,
                    Until::Enemy(d) => w
                        .objects
                        .iter()
                        .any(|o| o.hostile() && (o.center.0 / TILE as f32 - x).abs() < d),
                    Until::Hang => w.player.hanging != 0,
                };
                if met {
                    late = Some((rnd(&mut seed) % (react as u64 + 1)) as u32);
                }
            }
            match late.as_mut() {
                Some(0) => break,
                Some(n) => *n -= 1,
                None if elapsed > TIMEOUT => return (End::Stuck(l.n), inputs),
                None => {}
            }
        }
        held = l.jump;
        if verbose {
            let p = &w.player;
            let (x, y) = tiles(&w);
            println!(
                "{:6.2}s {:>3}: {:<14} x={x:5.1} y={y:5.1} v=({:4.0},{:4.0}) golpes={}{}",
                inputs.len() as f32 / SIM_HZ as f32,
                l.n,
                l.text,
                p.vel.0,
                p.vel.1,
                p.strikes,
                if p.on_ground { " suelo" } else { "" }
            );
        }
    }
    (End::Over, inputs)
}

/// Una partida con detalle y, después, `runs` partidas con reacción humana.
pub fn play(map: TileMap, tuning: Tuning, path: &str, out: Option<&str>, react_ms: u32, runs: u32) {
    let src = std::fs::read_to_string(path).expect("leer guion");
    let script = parse(&src).unwrap_or_else(|e| panic!("{path}: {e}"));
    let (end, inputs) = run(map.clone(), tuning.clone(), &script, 0, 1, true);
    println!(
        "resultado: {end:?} en {:.1} s",
        inputs.len() as f32 / SIM_HZ as f32
    );
    if let Some(o) = out {
        std::fs::write(o, crock_sim::replay::encode(&inputs)).expect("escribir repetición");
    }
    if end != End::Win {
        std::process::exit(1);
    }
    let react = react_ms * SIM_HZ / 1000;
    let mut wins = 0;
    let mut fails = std::collections::BTreeMap::new();
    for i in 0..runs {
        let seed = (i as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        match run(map.clone(), tuning.clone(), &script, react, seed, false).0 {
            End::Win => wins += 1,
            End::Dead(_, _, n) => *fails.entry((n, "muerte")).or_insert(0) += 1,
            End::Stuck(n) => *fails.entry((n, "atasco")).or_insert(0) += 1,
            End::Over => *fails.entry((0, "no llega")).or_insert(0) += 1,
        }
    }
    println!("con hasta {react_ms} ms de retraso: {wins}/{runs} partidas ganadas");
    for ((n, what), c) in fails {
        println!("  línea {n}: {c} × {what}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// Cada sala de los capítulos tiene un guion que la pasa por el camino
    /// previsto, y aguanta retrasos de reacción de hasta 60 ms.
    #[test]
    fn chapters_are_playable_by_hand() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let read = |p: String| {
            std::fs::read_to_string(root.join(&p)).unwrap_or_else(|e| panic!("{p}: {e}"))
        };
        let (tuning, _) = Tuning::parse(&read("tuning.cfg".into()));
        for chapter in 1..=3 {
            let chapter = format!("levels/capitulo{chapter}.txt");
            for room in read(chapter).lines().map(str::trim) {
                let Some(name) = room.strip_suffix(".tmj").filter(|_| !room.starts_with('#'))
                else {
                    continue;
                };
                let (map, _) =
                    crock_sim::tiled::load_file(&root.join("levels").join(room)).unwrap();
                let script = parse(&read(format!("src/guiones/{name}.txt"))).unwrap();
                let play =
                    |react, seed| run(map.clone(), tuning.clone(), &script, react, seed, false).0;
                assert_eq!(play(0, 1), End::Win, "{name}");
                let react = 60 * SIM_HZ / 1000;
                let wins = (1..=200u64)
                    .filter(|i| play(react, i.wrapping_mul(0x9e37_79b9_7f4a_7c15)) == End::Win)
                    .count();
                assert!(wins >= 160, "{name}: sólo {wins}/200 con reacción humana");
            }
        }
    }

    #[test]
    fn bad_scripts_are_rejected() {
        assert!(parse("R x>3 # bien\n- suelo").is_ok());
        for bad in ["R", "Q 1", "R x>a", "R luego"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}
