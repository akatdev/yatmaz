//! The smallest use of the core: push somebody over and watch them get up again.
use yatmaz_core::{HZ, Person, World, rig::CHEST};

fn main() {
    let mut world = World::crowd(&[Person::default()]).unwrap();
    world.taught(0, include_bytes!("../../web/getup-net.bin")).unwrap(); // The neural network.
    (0..HZ).for_each(|_| world.step()); // One second in steps of 1/120 s.
    world.perturb(0, CHEST, [0.; 3], [0., 0., 165.]); // In N s, from behind.
    for second in 1..=8 {
        (0..HZ).for_each(|_| world.step());
        let body = world.snapshot(0); // Position and rotation of 16 parts.
        println!("{second} s: {:?}, chest at {:.2} m", body.state, body.parts[CHEST].position[1]);
    }
}
