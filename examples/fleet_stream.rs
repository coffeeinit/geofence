//! 3. Fleet stream: thousands of drivers, hundreds of zones, throughput.
//!
//! 5,000 drivers random-walk through a city with 300 pickup-hotspot circles.
//! Shows how many zones each update actually has to test, and updates per second.
//!
//! Run: `cargo run --release --example fleet_stream`

use std::collections::HashMap;
use std::time::Instant;

use geofence::{Engine, EventKind, Precision, Zone};

#[path = "common/mod.rs"]
mod common;
use common::{banner, offset, scatter, Rng, BENGALURU};

pub fn run() {
    banner("3. FLEET STREAM: 5,000 drivers x 300 hotspot zones");

    let mut rng = Rng::new(2027);
    let mut engine = Engine::new(Precision::P6);
    for id in 0..300u64 {
        let (lat, lon) = scatter(&mut rng, BENGALURU, 12_000.0);
        let radius = 150.0 + rng.f64() * 450.0;
        engine
            .add_zone(Zone::circle(id, lat, lon, radius).with_exit_buffer(25.0))
            .unwrap();
    }

    let drivers = 5_000u64;
    let mut pos: Vec<(f64, f64)> = (0..drivers)
        .map(|_| scatter(&mut rng, BENGALURU, 12_000.0))
        .collect();

    let mut enters = 0u64;
    let mut exits = 0u64;
    let mut visits: HashMap<u64, u64> = HashMap::new();
    let steps = 60u64;

    let t = Instant::now();
    for step in 0..steps {
        for (id, p) in pos.iter_mut().enumerate() {
            // ~12 m/s for 30 s, random heading
            let a = rng.f64() * std::f64::consts::TAU;
            *p = offset(p.0, p.1, 360.0 * a.sin(), 360.0 * a.cos());
            for e in engine.update(id as u64, p.0, p.1, step * 30).unwrap() {
                match e.kind {
                    EventKind::Enter => {
                        enters += 1;
                        *visits.entry(e.zone).or_default() += 1;
                    }
                    EventKind::Exit => exits += 1,
                    EventKind::Dwell => {}
                }
            }
        }
    }
    let secs = t.elapsed().as_secs_f64();
    let updates = drivers * steps;

    println!(
        "{updates} position updates in {secs:.2} s ({:.0} updates/s)",
        updates as f64 / secs
    );
    println!("{enters} enter events, {exits} exit events");

    let mut top: Vec<(u64, u64)> = visits.into_iter().collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    println!("\nBusiest 5 zones (visits):");
    for (zone, n) in top.iter().take(5) {
        println!("  zone {zone:>3}: {n} visits");
    }
    let inside_now: usize = (0..300u64).map(|z| engine.entities_in(z).len()).sum();
    println!("\nDrivers inside some hotspot right now: {inside_now} (counting overlaps)");
}

fn main() {
    run();
}
