//! # geofence
//!
//! Geofence event engine in pure Rust. Feed it position streams, get
//! **enter**, **exit** and **dwell** events for circle, rectangle and polygon
//! zones. Built on [`geoidx`](https://docs.rs/geoidx): zones are registered in
//! its grid, so each update only tests the few zones near the point instead of all of them.
//!
//! ```
//! use geofence::{Engine, EventKind, Precision, Zone};
//!
//! let mut engine = Engine::new(Precision::P6);
//!
//! // A 500 m pickup zone; entities must be 40 m outside before they count as gone,
//! // and a Dwell event fires after 60 s inside.
//! engine
//!     .add_zone(Zone::circle(1, 12.9716, 77.5946, 500.0).with_exit_buffer(40.0).with_dwell(60))
//!     .unwrap();
//!
//! assert!(engine.update(7, 12.99, 77.60, 0).unwrap().is_empty()); // far away
//!
//! let ev = engine.update(7, 12.9716, 77.5946, 10).unwrap();
//! assert_eq!(ev[0].kind, EventKind::Enter);
//!
//! let ev = engine.update(7, 12.9716, 77.5946, 80).unwrap();
//! assert_eq!(ev[0].kind, EventKind::Dwell);
//!
//! let ev = engine.update(7, 13.05, 77.60, 120).unwrap();
//! assert_eq!(ev[0].kind, EventKind::Exit);
//! ```
//!
//! ## Behaviour
//!
//! * **Time is yours.** Every update carries a `ts` in seconds; the engine never reads a clock.
//! * **No flapping.** `Zone::with_exit_buffer` stops GPS jitter on the boundary from producing
//!   enter/exit storms. Entering is exact; leaving needs the buffer distance.
//! * **Out-of-order updates are ignored** (older `ts` than the entity's latest).
//! * **Deterministic output.** Events from one update are ordered exits, enters, dwells, then by zone id.
//! * **Limits.** Rectangles and polygons must not cross the antimeridian (split them); polygon
//!   containment is planar, which is accurate for city or region sized zones.

#![forbid(unsafe_code)]

mod engine;
mod error;
mod event;
mod shape;
mod zone;

pub use engine::Engine;
pub use error::{UpdateError, ZoneError};
pub use event::{Event, EventKind, Position};
pub use geoidx::Precision;
pub use shape::Shape;
pub use zone::Zone;

#[cfg(test)]
mod tests;
