//! 2. Service area polygon with a restricted hole and a no-parking rectangle.
//!
//! * a city service-area polygon (drivers get an alert when they leave it)
//! * a hole inside it (restricted area: not served)
//! * a rectangular no-parking zone
//! * `zones_at` to ask "which zones is this pickup point in?"
//!
//! Run: `cargo run --example service_area`

use geofence::{Engine, EventKind, Precision, Zone};

#[path = "common/mod.rs"]
mod common;
use common::banner;

const SERVICE_AREA: u64 = 1;
const NO_PARKING: u64 = 2;

pub fn run() {
    banner("2. SERVICE AREA: polygon with a hole, rectangle, point queries");

    // Rough demo outline of central Bengaluru (not survey data).
    let outline = vec![
        (13.045, 77.540),
        (13.045, 77.680),
        (12.990, 77.720),
        (12.900, 77.700),
        (12.880, 77.600),
        (12.920, 77.520),
    ];
    // A restricted block in the middle (e.g. a cantonment area): not served.
    let restricted = vec![
        (12.985, 77.595),
        (12.985, 77.615),
        (12.965, 77.615),
        (12.965, 77.595),
    ];

    let mut engine = Engine::new(Precision::P6);
    engine
        .add_zone(
            Zone::polygon(SERVICE_AREA, outline)
                .with_holes(vec![restricted])
                .with_exit_buffer(150.0),
        )
        .unwrap();
    engine
        .add_zone(Zone::rect(NO_PARKING, 12.9750, 12.9790, 77.6030, 77.6080))
        .unwrap();

    let label = |id: u64| match id {
        SERVICE_AREA => "service area",
        NO_PARKING => "no-parking",
        _ => "?",
    };

    println!("Which zones is each pickup point in?");
    for (name, lat, lon) in [
        ("Koramangala", 12.9352, 77.6245),
        ("Cantonment block", 12.9750, 77.6050), // inside the hole
        ("Residency Rd", 12.9770, 77.6060),     // hole + no-parking rect
        ("Hebbal", 13.0358, 77.5970),
        ("Mysuru Road (far)", 12.9500, 77.4500),
    ] {
        let zones: Vec<&str> = engine.zones_at(lat, lon).into_iter().map(label).collect();
        println!(
            "  {name:<20} -> {}",
            if zones.is_empty() {
                "outside every zone".to_string()
            } else {
                zones.join(" + ")
            }
        );
    }

    // A driver heads west out of the service area; alert on exit.
    println!("\nDriver 42 drives west along 12.93 N:");
    let mut ts = 0;
    for step in 0..=14 {
        let lon = 77.62 - step as f64 * 0.01;
        for e in engine.update(42, 12.93, lon, ts).unwrap() {
            let what = match e.kind {
                EventKind::Enter => "entered",
                EventKind::Exit => "LEFT",
                EventKind::Dwell => "dwelling in",
            };
            println!(
                "  t={ts:>3}s  lon {lon:.2}: driver {what} the {}",
                label(e.zone)
            );
        }
        ts += 30;
    }
    println!(
        "Drivers inside the service area now: {:?}",
        engine.entities_in(SERVICE_AREA)
    );
}

fn main() {
    run();
}
