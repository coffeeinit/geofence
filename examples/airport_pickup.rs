//! 1. Airport pickup lot: enter / dwell / exit, and why the exit buffer matters.
//!
//! A driver travels ~25 km to the airport, waits in the staging lot with a noisy
//! GPS, then leaves. The same trip is replayed with and without an exit buffer.
//!
//! Run: `cargo run --example airport_pickup`

use geofence::{Engine, EventKind, Precision, Zone};

#[path = "common/mod.rs"]
mod common;
use common::{banner, clock, jitter, offset, Rng};

const LOT: (f64, f64) = (13.2050, 77.7080);
const START: (f64, f64) = (12.9716, 77.5946);

/// Replay the trip and return how many events fired.
fn drive(buffer_m: f64, verbose: bool) -> usize {
    let mut engine = Engine::new(Precision::P6);
    engine
        .add_zone(
            Zone::circle(1, LOT.0, LOT.1, 800.0)
                .with_exit_buffer(buffer_m)
                .with_dwell(180),
        )
        .unwrap();

    let mut rng = Rng::new(11);
    let mut ts = 6 * 3600 + 30 * 60; // 06:30:00
    let mut events = 0usize;
    let mut show = |kind: EventKind, ts: u64, lat: f64, lon: f64| {
        events += 1;
        if verbose {
            let name = match kind {
                EventKind::Enter => "ENTER",
                EventKind::Dwell => "DWELL (3 min in the lot)",
                EventKind::Exit => "EXIT",
            };
            println!("  {}  {:<26} at ({lat:.4}, {lon:.4})", clock(ts), name);
        }
    };

    // 1. drive to the lot: 25 km at ~10 m/s, a GPS report every 15 s
    let steps = 170;
    for i in 0..=steps {
        let f = i as f64 / steps as f64;
        let lat = START.0 + (LOT.0 - START.0) * f;
        let lon = START.1 + (LOT.1 - START.1) * f;
        for e in engine.update(7, lat, lon, ts).unwrap() {
            show(e.kind, e.ts, e.lat, e.lon);
        }
        ts += 15;
    }
    // 2. wait ~10 minutes right on the edge of the zone (GPS wobbles +-60 m)
    let edge = offset(LOT.0, LOT.1, 790.0, 0.0);
    for _ in 0..40 {
        let (lat, lon) = jitter(&mut rng, edge.0, edge.1, 60.0);
        for e in engine.update(7, lat, lon, ts).unwrap() {
            show(e.kind, e.ts, e.lat, e.lon);
        }
        ts += 15;
    }
    // 3. leave with a rider
    for i in 1..=20 {
        let (lat, lon) = offset(LOT.0, LOT.1, 790.0 + i as f64 * 250.0, 0.0);
        for e in engine.update(7, lat, lon, ts).unwrap() {
            show(e.kind, e.ts, e.lat, e.lon);
        }
        ts += 15;
    }
    events
}

pub fn run() {
    banner("1. AIRPORT PICKUP LOT: enter / dwell / exit and the GPS-jitter buffer");

    println!("With a 100 m exit buffer:");
    let with = drive(100.0, true);

    let without = drive(0.0, false);
    println!(
        "\nSame trip, same noisy GPS:\n  with 100 m buffer : {with} events\n  with no buffer    : {without} events (enter/exit flapping on the boundary)"
    );
}

fn main() {
    run();
}
