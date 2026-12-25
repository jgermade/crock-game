//! Capítulo 3: la pluma (planear).

use super::*;

/// Hueco alto con la pluma junto al punto de aparición.
const SHAFT: &str = "
##############
#............#
#............#
#Pp..........#
###..........#
###..........#
###..........#
###..........#
###..........#
###..........#
###..........#
###..........#
##############
";

fn world(src: &str) -> World {
    World::new(TileMap::parse(src).unwrap(), Tuning::default())
}

fn hold(x: i8, y: i8, jump: bool) -> Input {
    Input {
        x,
        y,
        jump_held: jump,
        ..Default::default()
    }
}

fn run(w: &mut World, ticks: u32, input: Input) {
    for _ in 0..ticks {
        step(w, &input);
    }
}

/// Coge la pluma y sale al hueco.
fn airborne() -> World {
    let mut w = world(SHAFT);
    while w.player.on_ground || w.tick < 10 {
        step(&mut w, &hold(1, 0, false));
    }
    assert!(w.player.feather);
    w
}

#[test]
fn holding_jump_glides_and_releasing_falls() {
    let mut w = airborne();
    run(&mut w, SIM_HZ / 4, hold(0, 0, true));
    assert!(w.player.gliding);
    assert_eq!(w.player.vel.1, w.tuning.glide_fall);
    run(&mut w, SIM_HZ / 10, hold(0, 0, false));
    assert!(!w.player.gliding);
    assert!(w.player.vel.1 > w.tuning.glide_fall * 2.0);
    // Abrirla en plena caída frena enseguida; abajo la cierra.
    run(&mut w, SIM_HZ / 10, hold(0, 0, true));
    assert_eq!(w.player.vel.1, w.tuning.glide_fall);
    run(&mut w, SIM_HZ / 20, hold(0, 1, true));
    assert!(!w.player.gliding);
}

#[test]
fn no_glide_without_the_feather() {
    let mut w = world(&SHAFT.replace('p', "."));
    run(&mut w, SIM_HZ / 2, hold(1, 0, true));
    assert!(!w.player.gliding);
    assert!(w.player.vel.1 > w.tuning.glide_fall * 2.0);
}

#[test]
fn the_feather_does_not_change_the_jump_itself() {
    let height = |src: &str| {
        let mut w = world(src);
        run(&mut w, SIM_HZ / 4, hold(1, 0, false));
        run(&mut w, SIM_HZ / 10, hold(0, 0, false));
        step(
            &mut w,
            &Input {
                jump_pressed: true,
                ..hold(0, 0, true)
            },
        );
        let mut top = w.player.pos.1;
        for _ in 0..SIM_HZ {
            step(&mut w, &hold(0, 0, true));
            top = top.min(w.player.pos.1);
        }
        top
    };
    let flat = "
########
#......#
#......#
#......#
#......#
#......#
#Pp....#
########
";
    assert_eq!(height(flat), height(&flat.replace('p', ".")));
}

#[test]
fn the_feather_is_lost_on_death_and_room_change() {
    let mut w = airborne();
    w.die();
    assert!(!w.player.feather && w.feather_available());
    let room = || TileMap::parse(SHAFT).unwrap();
    let mut w = World::with_rooms(vec![room(), room()], Tuning::default());
    w.player.feather = true;
    w.goto_room(1);
    assert!(!w.player.feather);
}

#[test]
fn fire_burns_the_feather_and_it_grows_back() {
    let mut w = world(
        "
#########
#.......#
#P.p..f.#
#########
",
    );
    run(&mut w, SIM_HZ / 3, hold(1, 0, false));
    assert!(w.player.feather && !w.feather_available());
    run(&mut w, SIM_HZ / 3, hold(1, 0, false));
    assert!(!w.player.feather && w.feather_available());
    assert!(w.events.iter().any(|e| matches!(e, SimEvent::Burn { .. })));
    run(&mut w, SIM_HZ, hold(-1, 0, false));
    assert!(w.player.feather);
}
