use crate::*;

const BLR: (f64, f64) = (12.9716, 77.5946);

fn north(lat: f64, meters: f64) -> f64 {
    lat + meters / 111_320.0
}

fn kinds(ev: &[Event]) -> Vec<EventKind> {
    ev.iter().map(|e| e.kind).collect()
}

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
}

#[test]
fn enter_then_exit_circle() {
    let mut e = Engine::new(Precision::P6);
    e.add_zone(Zone::circle(1, BLR.0, BLR.1, 1_000.0)).unwrap();

    assert!(e
        .update(1, north(BLR.0, 5_000.0), BLR.1, 0)
        .unwrap()
        .is_empty());
    let ev = e.update(1, BLR.0, BLR.1, 10).unwrap();
    assert_eq!(kinds(&ev), vec![EventKind::Enter]);
    assert_eq!((ev[0].entity, ev[0].zone, ev[0].ts), (1, 1, 10));
    assert!(e
        .update(1, north(BLR.0, 100.0), BLR.1, 20)
        .unwrap()
        .is_empty());
    assert_eq!(e.inside_of(1), vec![1]);
    assert_eq!(e.entities_in(1), vec![1]);

    let ev = e.update(1, north(BLR.0, 5_000.0), BLR.1, 30).unwrap();
    assert_eq!(kinds(&ev), vec![EventKind::Exit]);
    assert!(e.inside_of(1).is_empty());
}

#[test]
fn exit_buffer_stops_flapping() {
    let mut e = Engine::new(Precision::P7);
    e.add_zone(Zone::circle(1, BLR.0, BLR.1, 100.0).with_exit_buffer(30.0))
        .unwrap();
    e.update(1, BLR.0, BLR.1, 0).unwrap();

    // 110 m: outside the circle but inside the 30 m buffer, so still "in".
    assert!(e
        .update(1, north(BLR.0, 110.0), BLR.1, 1)
        .unwrap()
        .is_empty());
    assert_eq!(e.inside_of(1), vec![1]);
    // 140 m: past the buffer.
    assert_eq!(
        kinds(&e.update(1, north(BLR.0, 140.0), BLR.1, 2).unwrap()),
        vec![EventKind::Exit]
    );
    // Coming back to 110 m does not re-enter: entering is exact.
    assert!(e
        .update(1, north(BLR.0, 110.0), BLR.1, 3)
        .unwrap()
        .is_empty());
    assert_eq!(
        kinds(&e.update(1, north(BLR.0, 90.0), BLR.1, 4).unwrap()),
        vec![EventKind::Enter]
    );
}

#[test]
fn dwell_fires_once_per_visit() {
    let mut e = Engine::new(Precision::P7);
    e.add_zone(Zone::circle(1, BLR.0, BLR.1, 200.0).with_dwell(60))
        .unwrap();
    e.update(1, BLR.0, BLR.1, 100).unwrap();
    assert!(e.update(1, BLR.0, BLR.1, 130).unwrap().is_empty());
    assert_eq!(
        kinds(&e.update(1, BLR.0, BLR.1, 160).unwrap()),
        vec![EventKind::Dwell]
    );
    assert!(e.update(1, BLR.0, BLR.1, 400).unwrap().is_empty());

    // leave and come back: a new visit, a new dwell
    e.update(1, north(BLR.0, 5_000.0), BLR.1, 500).unwrap();
    e.update(1, BLR.0, BLR.1, 600).unwrap();
    assert_eq!(
        kinds(&e.update(1, BLR.0, BLR.1, 660).unwrap()),
        vec![EventKind::Dwell]
    );
}

#[test]
fn tick_fires_dwell_for_silent_entities() {
    let mut e = Engine::new(Precision::P7);
    e.add_zone(Zone::circle(1, BLR.0, BLR.1, 200.0).with_dwell(60))
        .unwrap();
    e.update(9, BLR.0, BLR.1, 0).unwrap();
    assert!(e.tick(30).is_empty());
    let ev = e.tick(61);
    assert_eq!(kinds(&ev), vec![EventKind::Dwell]);
    assert_eq!((ev[0].entity, ev[0].ts), (9, 61));
    assert!(e.tick(500).is_empty());
}

#[test]
fn polygon_with_hole() {
    let outer = vec![
        (12.90, 77.50),
        (12.90, 77.70),
        (13.05, 77.70),
        (13.05, 77.50),
    ];
    let hole = vec![
        (12.97, 77.58),
        (12.97, 77.62),
        (13.00, 77.62),
        (13.00, 77.58),
    ];
    let mut e = Engine::new(Precision::P6);
    e.add_zone(Zone::polygon(1, outer).with_holes(vec![hole]))
        .unwrap();

    assert_eq!(e.zones_at(12.92, 77.52), vec![1]);
    assert!(e.zones_at(12.985, 77.60).is_empty()); // inside the hole
    assert!(e.zones_at(12.80, 77.60).is_empty()); // outside
    assert_eq!(
        kinds(&e.update(1, 12.92, 77.52, 0).unwrap()),
        vec![EventKind::Enter]
    );
    assert_eq!(
        kinds(&e.update(1, 12.985, 77.60, 1).unwrap()),
        vec![EventKind::Exit]
    );
    assert_eq!(
        kinds(&e.update(1, 12.92, 77.52, 2).unwrap()),
        vec![EventKind::Enter]
    );
}

#[test]
fn rect_zone() {
    let mut e = Engine::new(Precision::P6);
    e.add_zone(Zone::rect(5, 12.95, 13.00, 77.55, 77.65))
        .unwrap();
    assert_eq!(e.zones_at(12.97, 77.60), vec![5]);
    assert!(e.zones_at(13.10, 77.60).is_empty());
    assert!(e.zones_at(12.97, 77.70).is_empty());
}

#[test]
fn moving_between_zones_reports_exit_before_enter() {
    let mut e = Engine::new(Precision::P6);
    e.add_zone(Zone::circle(1, BLR.0, BLR.1, 300.0)).unwrap();
    e.add_zone(Zone::circle(2, north(BLR.0, 1_000.0), BLR.1, 300.0))
        .unwrap();
    e.update(1, BLR.0, BLR.1, 0).unwrap();
    let ev = e.update(1, north(BLR.0, 1_000.0), BLR.1, 10).unwrap();
    assert_eq!(kinds(&ev), vec![EventKind::Exit, EventKind::Enter]);
    assert_eq!((ev[0].zone, ev[1].zone), (1, 2));
}

#[test]
fn replacing_a_zone_moves_it() {
    let mut e = Engine::new(Precision::P7);
    e.add_zone(Zone::circle(1, BLR.0, BLR.1, 300.0)).unwrap();
    assert_eq!(e.zones_at(BLR.0, BLR.1), vec![1]);
    e.add_zone(Zone::circle(1, 19.076, 72.8777, 300.0)).unwrap(); // now Mumbai
    assert!(e.zones_at(BLR.0, BLR.1).is_empty());
    assert_eq!(e.zones_at(19.076, 72.8777), vec![1]);
    assert_eq!(e.zone_count(), 1);
}

#[test]
fn removing_a_zone_exits_everyone_inside() {
    let mut e = Engine::new(Precision::P6);
    e.add_zone(Zone::circle(1, BLR.0, BLR.1, 500.0)).unwrap();
    e.update(10, BLR.0, BLR.1, 0).unwrap();
    e.update(11, BLR.0, BLR.1, 0).unwrap();
    e.update(12, 19.0, 72.8, 0).unwrap();

    let ev = e.remove_zone(1, 50).unwrap();
    assert_eq!(
        ev.iter().map(|x| x.entity).collect::<Vec<_>>(),
        vec![10, 11]
    );
    assert!(ev.iter().all(|x| x.kind == EventKind::Exit && x.ts == 50));
    assert!(e.remove_zone(1, 60).is_none());
    assert!(e.zones_at(BLR.0, BLR.1).is_empty());
    assert!(e.inside_of(10).is_empty());
}

#[test]
fn removing_an_entity_exits_its_zones() {
    let mut e = Engine::new(Precision::P6);
    e.add_zone(Zone::circle(1, BLR.0, BLR.1, 500.0)).unwrap();
    e.add_zone(Zone::circle(2, BLR.0, BLR.1, 800.0)).unwrap();
    e.update(3, BLR.0, BLR.1, 0).unwrap();
    let ev = e.remove_entity(3, 9);
    assert_eq!(ev.iter().map(|x| x.zone).collect::<Vec<_>>(), vec![1, 2]);
    assert_eq!(e.entity_count(), 0);
    assert!(e.remove_entity(3, 10).is_empty());
}

#[test]
fn stale_updates_are_ignored() {
    let mut e = Engine::new(Precision::P6);
    e.add_zone(Zone::circle(1, BLR.0, BLR.1, 500.0)).unwrap();
    e.update(1, BLR.0, BLR.1, 100).unwrap(); // enter
                                             // an older report from far away arrives late: ignored, no exit
    assert!(e.update(1, 19.0, 72.8, 50).unwrap().is_empty());
    assert_eq!(e.inside_of(1), vec![1]);
}

#[test]
fn rejects_bad_input() {
    let mut e = Engine::new(Precision::P6);
    assert_eq!(e.update(1, 91.0, 0.0, 0), Err(UpdateError::InvalidLatitude));
    assert_eq!(
        e.update(1, 0.0, f64::NAN, 0),
        Err(UpdateError::InvalidLongitude)
    );
    assert!(e.add_zone(Zone::circle(1, 0.0, 0.0, 0.0)).is_err());
    assert!(e.add_zone(Zone::circle(1, 0.0, 0.0, f64::NAN)).is_err());
    assert!(e.add_zone(Zone::circle(1, 95.0, 0.0, 10.0)).is_err());
    assert!(e.add_zone(Zone::rect(1, 2.0, 1.0, 0.0, 1.0)).is_err());
    assert!(e
        .add_zone(Zone::polygon(1, vec![(0.0, 0.0), (1.0, 1.0)]))
        .is_err());
    assert_eq!(
        e.add_zone(Zone::circle(1, 0.0, 0.0, 10.0).with_exit_buffer(-1.0)),
        Err(ZoneError::InvalidBuffer)
    );
    // a polygon across the antimeridian is rejected with a hint to split it
    assert!(e
        .add_zone(Zone::polygon(
            1,
            vec![(0.0, 179.0), (1.0, -179.0), (1.0, 179.5)]
        ))
        .is_err());
    assert_eq!(e.zone_count(), 0);
}

#[test]
fn circle_across_the_antimeridian() {
    let mut e = Engine::new(Precision::P6);
    e.add_zone(Zone::circle(1, 0.0, 179.99, 5_000.0)).unwrap();
    assert_eq!(e.zones_at(0.0, -179.98), vec![1]); // ~3.3 km east across the line
    assert_eq!(e.zones_at(0.0, 179.97), vec![1]);
    assert!(e.zones_at(0.0, -179.90).is_empty());
}

#[test]
fn circle_around_the_pole() {
    let mut e = Engine::new(Precision::P5);
    e.add_zone(Zone::circle(1, 89.9, 0.0, 50_000.0)).unwrap();
    assert_eq!(e.zones_at(89.95, 100.0), vec![1]);
    assert_eq!(e.zones_at(89.95, -120.0), vec![1]);
    assert!(e.zones_at(88.0, 0.0).is_empty());
}

#[test]
fn huge_zone_uses_the_large_path() {
    let mut e = Engine::new(Precision::P9); // tiny cells, would need millions
    e.add_zone(Zone::circle(1, BLR.0, BLR.1, 3_000_000.0))
        .unwrap();
    e.add_zone(Zone::circle(2, BLR.0, BLR.1, 100.0)).unwrap();
    assert_eq!(e.zones_at(BLR.0, BLR.1), vec![1, 2]);
    assert_eq!(e.zones_at(19.076, 72.8777), vec![1]); // Mumbai, ~840 km away
    assert!(e.zones_at(51.5, -0.12).is_empty()); // London
    let ev = e.update(1, BLR.0, BLR.1, 0).unwrap();
    assert_eq!(ev.len(), 2);
    e.remove_zone(1, 1).unwrap();
    assert_eq!(e.zones_at(19.076, 72.8777), Vec::<u64>::new());
}

#[test]
fn feed_processes_a_stream_and_skips_garbage() {
    let mut e = Engine::new(Precision::P6);
    e.add_zone(Zone::circle(1, BLR.0, BLR.1, 500.0)).unwrap();
    let ev = e.feed([
        Position::new(1, 50.0, 50.0, 0),
        Position::new(1, 999.0, 0.0, 1), // invalid, skipped
        Position::new(1, BLR.0, BLR.1, 2),
        Position::new(1, 50.0, 50.0, 3),
    ]);
    assert_eq!(kinds(&ev), vec![EventKind::Enter, EventKind::Exit]);
}

#[test]
fn polygon_outside_distance_is_about_right() {
    let d = 0.01; // degrees
    let sq = vec![
        (BLR.0 - d, BLR.1 - d),
        (BLR.0 - d, BLR.1 + d),
        (BLR.0 + d, BLR.1 + d),
        (BLR.0 + d, BLR.1 - d),
    ];
    let shape = Shape::Polygon {
        outer: sq,
        holes: vec![],
    };
    assert_eq!(shape.outside_distance_m(BLR.0, BLR.1), 0.0);
    // 0.01 degrees north of the north edge is about 1113 m
    let dist = shape.outside_distance_m(BLR.0 + 2.0 * d, BLR.1);
    assert!((dist - 1113.0).abs() < 10.0, "{dist}");

    let c = Shape::Circle {
        lat: BLR.0,
        lon: BLR.1,
        radius_m: 100.0,
    };
    let dist = c.outside_distance_m(north(BLR.0, 250.0), BLR.1);
    assert!((dist - 150.0).abs() < 1.0, "{dist}");
}

#[test]
fn grid_lookup_equals_brute_force() {
    for precision in [Precision::P4, Precision::P6, Precision::P8] {
        let mut rng = Lcg(0xC0FFEE ^ precision.get() as u64);
        let mut e = Engine::new(precision);
        let mut shapes: Vec<Shape> = Vec::new();

        for id in 0..120u64 {
            let lat = rng.range(12.6, 13.3);
            let lon = rng.range(77.3, 77.9);
            let zone = match id % 3 {
                0 => Zone::circle(id, lat, lon, rng.range(50.0, 9_000.0)),
                1 => {
                    let (h, w) = (rng.range(0.002, 0.08), rng.range(0.002, 0.08));
                    Zone::rect(id, lat, lat + h, lon, lon + w)
                }
                _ => {
                    // a random star-ish polygon around (lat, lon)
                    let n = 5 + (rng.next() * 6.0) as usize;
                    let r = rng.range(0.003, 0.07);
                    let ring: Vec<(f64, f64)> = (0..n)
                        .map(|i| {
                            let a = i as f64 / n as f64 * std::f64::consts::TAU;
                            let rr = r * rng.range(0.5, 1.0);
                            (lat + rr * a.sin(), lon + rr * a.cos())
                        })
                        .collect();
                    Zone::polygon(id, ring)
                }
            };
            shapes.push(zone.shape.clone());
            e.add_zone(zone).unwrap();
        }

        for _ in 0..4_000 {
            let lat = rng.range(12.5, 13.4);
            let lon = rng.range(77.2, 78.0);
            let expected: Vec<u64> = shapes
                .iter()
                .enumerate()
                .filter(|(_, s)| s.contains(lat, lon))
                .map(|(i, _)| i as u64)
                .collect();
            assert_eq!(
                e.zones_at(lat, lon),
                expected,
                "{precision:?} at {lat},{lon}"
            );
        }
    }
}

#[test]
fn engine_events_match_a_naive_replay() {
    let mut rng = Lcg(77);
    let mut e = Engine::new(Precision::P6);
    let mut zones = Vec::new();
    for id in 0..30u64 {
        let z = Zone::circle(
            id,
            rng.range(12.8, 13.1),
            rng.range(77.4, 77.8),
            rng.range(300.0, 4_000.0),
        );
        zones.push(z.clone());
        e.add_zone(z).unwrap();
    }
    // naive model: set of zones each of 20 entities is inside
    let mut model: Vec<std::collections::BTreeSet<u64>> = vec![Default::default(); 20];
    for step in 0..300u64 {
        for ent in 0..20u64 {
            let (lat, lon) = (rng.range(12.8, 13.1), rng.range(77.4, 77.8));
            let now: std::collections::BTreeSet<u64> = zones
                .iter()
                .filter(|z| z.shape.contains(lat, lon))
                .map(|z| z.id)
                .collect();
            let prev = &model[ent as usize];
            let want_enter: Vec<u64> = now.difference(prev).copied().collect();
            let want_exit: Vec<u64> = prev.difference(&now).copied().collect();

            let ev = e.update(ent, lat, lon, step).unwrap();
            let got_enter: Vec<u64> = ev
                .iter()
                .filter(|x| x.kind == EventKind::Enter)
                .map(|x| x.zone)
                .collect();
            let got_exit: Vec<u64> = ev
                .iter()
                .filter(|x| x.kind == EventKind::Exit)
                .map(|x| x.zone)
                .collect();
            assert_eq!(got_enter, want_enter);
            assert_eq!(got_exit, want_exit);
            model[ent as usize] = now;
        }
    }
}
