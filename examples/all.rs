//! Runs all three geofence examples in one go.
//!
//! Run: `cargo run --release --example all`
#![allow(clippy::duplicate_mod)]

#[allow(dead_code)]
#[path = "airport_pickup.rs"]
mod airport_pickup;
#[allow(dead_code)]
#[path = "fleet_stream.rs"]
mod fleet_stream;
#[allow(dead_code)]
#[path = "service_area.rs"]
mod service_area;

fn main() {
    airport_pickup::run();
    service_area::run();
    fleet_stream::run();
    println!("\nAll examples finished.");
}
