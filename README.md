<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/github/ci/coffeeinit/geofence?workflow=ci.yml&variant=secondary&size=sm&mode=dark" />
    <img alt="CI status" src="https://shieldcn.dev/github/ci/coffeeinit/geofence?workflow=ci.yml&variant=secondary&size=sm&mode=light" />
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/github/release/coffeeinit/geofence?variant=secondary&size=sm&mode=dark" />
    <img alt="Latest release" src="https://shieldcn.dev/github/release/coffeeinit/geofence?variant=secondary&size=sm&mode=light" />
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/github/license/coffeeinit/geofence?variant=secondary&size=sm&mode=dark" />
    <img alt="License" src="https://shieldcn.dev/github/license/coffeeinit/geofence?variant=secondary&size=sm&mode=light" />
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/github/stars/coffeeinit/geofence?variant=secondary&size=sm&mode=dark" />
    <img alt="GitHub stars" src="https://shieldcn.dev/github/stars/coffeeinit/geofence?variant=secondary&size=sm&mode=light" />
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/github/last-commit/coffeeinit/geofence?variant=secondary&size=sm&mode=dark" />
    <img alt="Last commit" src="https://shieldcn.dev/github/last-commit/coffeeinit/geofence?variant=secondary&size=sm&mode=light" />
  </picture>
</p>

# geofence

Geofence event engine in pure Rust. Feed it position streams, get **enter**,
**exit** and **dwell** events for circle, rectangle and polygon zones.

Built on [`geoidx`](https://crates.io/crates/geoidx): zones are registered in its
grid, so every update only tests the few zones near the point, not all of them.

```sh
cargo add geofence
```

MSRV 1.75. Depends only on `geoidx` (optional `serde` feature). No `unsafe`.

## Quick start

```rust
use geofence::{Engine, EventKind, Precision, Zone};

fn main() {
    let mut engine = Engine::new(Precision::P6);

    // 500 m pickup zone. Leaving needs 40 m beyond the edge (GPS jitter guard),
    // and a Dwell event fires after 60 s inside.
    engine
        .add_zone(Zone::circle(1, 12.9716, 77.5946, 500.0).with_exit_buffer(40.0).with_dwell(60))
        .unwrap();

    // driver 7 reports positions: (lat, lon, timestamp in seconds)
    for (lat, lon, ts) in [(12.99, 77.60, 0), (12.9716, 77.5946, 10), (12.9716, 77.5946, 80)] {
        for event in engine.update(7, lat, lon, ts).unwrap() {
            println!("{:?} entity {} zone {} at t={}", event.kind, event.entity, event.zone, event.ts);
        }
    }
}
```

## Zones

```rust
Zone::circle(id, lat, lon, radius_m)
Zone::rect(id, lat_min, lat_max, lon_min, lon_max)
Zone::polygon(id, vec![(lat, lon), ...]).with_holes(vec![hole_ring])

zone.with_exit_buffer(30.0)   // meters outside before an Exit fires (jitter guard)
zone.with_dwell(120)          // seconds inside before a Dwell fires
```

## Engine

| Call | What it does |
|---|---|
| `add_zone(zone)` | add or replace a zone (same id replaces) |
| `remove_zone(id, ts)` | remove a zone, returns `Exit` events for everyone inside |
| `update(entity, lat, lon, ts)` | one position report, returns the events it caused |
| `feed(positions)` | process a stream of `Position` reports |
| `tick(now)` | fire due `Dwell` events for entities that stopped reporting |
| `remove_entity(entity, ts)` | stop tracking, returns `Exit` events |
| `zones_at(lat, lon)` | which zones contain this point |
| `inside_of(entity)` / `entities_in(zone)` | current membership |

## Behaviour

* **Time is yours.** Every update carries a `ts` in seconds; the engine never reads a clock, so replays and tests are deterministic.
* **No flapping.** Entering is exact; leaving needs the zone's `exit_buffer_m`. In the `airport_pickup` example a noisy GPS parked on the boundary produces 18 events without a buffer and 3 with one.
* **Out-of-order updates are ignored** (a `ts` older than the entity's latest).
* **Deterministic output.** Events from one update come as exits, then enters, then dwells, each ordered by zone id.
* **Exact for any precision.** `Engine::new(Precision::P6)` only tunes speed; pick cells about as large as your typical zone (`Precision::for_radius_m`). Very large zones fall back to a check-every-update list automatically.
* **Limits.** Rectangles and polygons must not cross the antimeridian (split them into two zones); polygon containment is planar in lat/lon, accurate for city or region sized zones. Circles use great-circle distance and work across the antimeridian and over the poles.

## Examples

```sh
cargo run --release --example all       # all three
cargo run --example airport_pickup      # enter / dwell / exit + exit-buffer comparison
cargo run --example service_area        # polygon with a hole, rectangle, zones_at
cargo run --release --example fleet_stream   # 5,000 drivers x 300 zones, throughput
```

## serde

`cargo add geofence --features serde` derives `Serialize`/`Deserialize` for `Zone`, `Shape`, `Event`, `EventKind` and `Position`.

## License

MIT
