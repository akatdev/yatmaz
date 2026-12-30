//! Do children stand, fall when pushed and get up again?
//!   children NET.bin|- [kind=game|real|size|legs] [pushes=48] [seconds=40] [age,age]
//! BONES="arms legs" changes only these bones. MUSCLE=1.3 stronger for the weight than a grown-up. TURN=11 shifts the directions, BRIEF=1 stops each run once the child is up, SIDE=3 follows one push,
//! with EVERY=12 every 12th step, as text. TELL=1 prints one line per fall.
//! `game`: a grown-up made small, `real` the same with the head a child really has,
//! `size` also with the bones of a child, `legs` measured by its legs instead of its height, see `child`.
//! Seconds are the child's own. As many pushes as asked from all sides, 110, 130 and
//! 150 N s for 77.4 kg.
use yatmaz_core::{build::Build, rig::*, *};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Age, m, kg, share of the weight in the head, legs next to those of a grown-up made as
/// small: `child.gd` and `folk/examples/child.rs` of the game.
const AGES: [(u32, f32, f32, f32, f32); 7] = [
    (1, 0.75, 9.3, 0.22, 0.81),
    (2, 0.865, 11.9, 0.2, 0.84),
    (3, 0.956, 14.1, 0.185, 0.87),
    (5, 1.10, 18.2, 0.16, 0.92),
    (8, 1.27, 25.2, 0.125, 0.95),
    (11, 1.44, 36.0, 0.095, 0.98),
    (13, 1.56, 45.5, 0.08, 1.0),
];

/// The body and how large it is next to the grown-up's.
fn child(kind: &str, (age, height, kilos, head, legs): (u32, f32, f32, f32, f32)) -> (Build, f32) {
    let bones = kind.starts_with("size");
    let game = kind == "game";
    let tall = height / 1.75;
    // Legs, arms and trunk of a child are nearly equally short, only the head is large.
    // Measured by its legs it is an ordinary body with a very large head.
    let size = if kind == "legs" { tall * legs } else { tall };
    let whole = kilos / size.powi(3);
    let skull = 0.93 / size;
    let (head, skull) = if game { (head.min(0.16), skull.min(1.4)) } else { (head, skull) };
    let mut b = Build::person(whole, 0.18);
    let legs = if kind == "legs" { 1. } else { legs };
    (LEFT_LEG..N).for_each(|i| b.mass[i] *= legs);
    let low: f32 = b.mass[LEFT_LEG..].iter().sum();
    let rest = whole - low - b.mass[HEAD];
    (0..LEFT_LEG).for_each(|i| b.mass[i] *= (whole * (1. - head) - low) / rest);
    b.mass[HEAD] = whole * head;
    b.muscle *= std::env::var("MUSCLE").map_or(1., |k| k.parse::<f32>().unwrap());
    b.size[HEAD] = [skull; 3];
    let up = [0., 0.158 * (skull - 1.), 0.];
    if bones {
        // Bones as the game draws them, `child.gd`: what the head leaves goes to the trunk.
        let arms = 0.86 + 0.14 * ((age - 1) as f32 / 11.).min(1.);
        let trunk = ((1.93 * size - 0.953 * size * legs - 0.267) / (0.67 * size)).clamp(0.7, 1.05);
        let only = std::env::var("BONES").unwrap_or("trunk arms legs".into());
        let part = |name: &str, long: f32| if only.contains(name) { long } else { 1. };
        let (trunk, arms, legs) = (part("trunk", trunk), part("arms", arms), part("legs", legs));
        b.long = std::array::from_fn(|i| match i {
            HEAD => 1.,
            0..HEAD => trunk,
            LEFT_ARM..LEFT_LEG => arms,
            LEFT_FOOT | RIGHT_FOOT => 1.,
            _ => legs,
        });
    }
    (b.shift[HEAD], b.center[HEAD]) = (up, up);
    (b, size)
}

fn start(build: &Build, net: Option<&[u8]>) -> World {
    let mut d = World::new();
    assert!(d.build(1, build));
    d.relax(1);
    for t in 0..9 * HZ / 2 {
        if t == 2 * HZ {
            d.alone(1);
            d.untether(1);
        }
        d.step();
    }
    if let Some(net) = net {
        d.taught(1, net).unwrap();
    } else {
        d.settles(1, true);
    }
    d
}

#[derive(Default, Clone)]
struct Run {
    fell: bool,
    up: Option<f32>,
    again: bool,
    end: bool,
}

/// One frame as a line of text.
fn frame(d: &World, t: u32) {
    let s = d.snapshot(1);
    let all = s.parts.iter().flat_map(|p| p.position.iter().chain(&p.rotation));
    println!("{:.1} {:.2} {} {}", t as f32 * DT, s.rise, s.state as u8, all.map(|v| format!("{v:.4}")).collect::<Vec<_>>().join(" "));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |i: usize, d: &str| args.get(i).cloned().unwrap_or(d.into());
    let net = std::fs::read(get(0, "web/getup-net.bin")).ok();
    let kind = get(1, "real");
    let pushes: usize = get(2, "48").parse().unwrap();
    let seconds: f32 = get(3, "40").parse().unwrap();
    let ages: Vec<u32> = get(4, "").split(',').filter_map(|a| a.parse().ok()).collect();
    let who: Vec<_> = AGES
        .into_iter()
        .filter(|a| ages.is_empty() || ages.contains(&a.0))
        .map(|a| (a.0, child(&kind, a)))
        .collect();
    let rooms: Vec<World> = who.iter().map(|(_, (b, _))| start(b, net.as_deref())).collect();
    let shift = std::env::var("TURN").map_or(0., |a| a.parse::<f32>().unwrap()).to_radians();
    let only: Option<usize> = std::env::var("SIDE").ok().map(|a| a.parse().unwrap());
    let every: u32 = std::env::var("EVERY").map_or(0, |k| k.parse().unwrap());
    let draw = every > 0;
    if let (true, Some(_)) = (draw, only) {
        println!("room {}", rooms[0].room(1).iter().flatten().map(|x| format!("{x:.3}")).collect::<Vec<_>>().join(" "));
    }
    let quick = std::env::var("BRIEF").is_ok();
    let next = AtomicUsize::new(0);
    let mut done: Vec<(usize, Run)> = std::thread::scope(|s| {
        let work: Vec<_> = (0..4)
            .map(|_| {
                s.spawn(|| {
                    let mut mine = vec![];
                    loop {
                        let n = next.fetch_add(1, Relaxed);
                        if n >= who.len() * pushes {
                            return mine;
                        }
                        if only.is_some_and(|o| n % pushes != o) {
                            mine.push((n, Run::default()));
                            continue;
                        }
                        let (_, (b, size)) = &who[n / pushes];
                        let k = n % pushes;
                        let mut d = rooms[n / pushes].branch();
                        let turn = shift + k as f32 * std::f32::consts::TAU * 3. / pushes as f32;
                        let j = [110., 130., 150.][k * 3 / pushes] * b.kilos() / 77.4;
                        d.perturb(1, CHEST, [0., 0.075, 0.], [turn.cos() * j, 0., turn.sin() * j]);
                        let (mut r, mut calm) = (Run::default(), 0);
                        for t in 0..(seconds / size.sqrt()) as u32 * HZ {
                            d.step();
                            if draw && only == Some(k) && t % every == 0 {
                                frame(&d, t);
                            }
                            let state = d.snapshot(1).state;
                            if state == State::Fallen {
                                r.again |= r.up.is_some();
                                r.fell = true;
                            }
                            calm = if r.fell && state == State::Standing { calm + 1 } else { 0 };
                            if calm == 3 * HZ && r.up.is_none() {
                                r.up = Some(((t + 1) as f32 * DT - 3.) * size.sqrt());
                                if quick {
                                    break;
                                }
                            }
                        }
                        r.end = d.snapshot(1).state == State::Standing;
                        if only.is_none() && std::env::var("TELL").is_ok() {
                            eprintln!("{} years, push {k}: {}", who[n / pushes].0, if !r.fell { "did not fall".into() } else { r.up.map_or("NEVER UP".into(), |t| format!("{t:.1} s")) });
                        }
                        mine.push((n, r));
                    }
                })
            })
            .collect();
        work.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    done.sort_by_key(|d| d.0);
    println!("{kind}, network {}, {seconds} s", net.is_some());
    let mut sum = [0; 4];
    for (i, (age, (b, size))) in who.iter().enumerate() {
        let of = &done[i * pushes..][..pushes];
        let count = |f: fn(&Run) -> bool| of.iter().filter(|d| f(&d.1)).count();
        let mut times: Vec<f32> = of.iter().filter_map(|d| d.1.up).collect();
        times.sort_by(f32::total_cmp);
        let all = [count(|r| r.fell), times.len(), count(|r| r.fell && r.end), count(|r| r.again)];
        (0..4).for_each(|i| sum[i] += all[i]);
        println!(
            "{age:>2} years {:>5.1} kg, size {size:.2}, head {:.2} times, stands {} | fell {:>3}, got up {:>3}, stands at the end {:>3}, fell again {:>3}, half of them {:>4.1} s",
            b.kilos(), b.size[HEAD][0], rooms[i].snapshot(1).state == State::Standing,
            all[0], all[1], all[2], all[3], times.get(times.len() / 2).copied().unwrap_or(f32::NAN)
        );
    }
    println!("in all fell {}, got up {}, stands at the end {}, fell again {}", sum[0], sum[1], sum[2], sum[3]);
}
