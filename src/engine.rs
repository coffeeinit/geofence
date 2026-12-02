//! The engine: zones in a grid, entities with state, events out.

use std::collections::HashMap;

use geoidx::{Grid, Precision};

use crate::error::{UpdateError, ZoneError};
use crate::event::{Event, EventKind, Position};
use crate::zone::Zone;

/// Zones covering more cells than this are checked on every update instead of
/// being registered cell by cell (keeps huge zones from eating memory).
const MAX_COVER_CELLS: u64 = 4096;

#[derive(Debug, Clone, Copy)]
struct Presence {
    entered_at: u64,
    dwelled: bool,
}

#[derive(Debug, Default)]
struct EntityState {
    inside: HashMap<u64, Presence>,
    last: Option<(f64, f64, u64)>,
}

/// Watches position streams and reports zone enter / exit / dwell events.
///
/// Time is supplied by the caller as `ts` (seconds), so the engine is
/// deterministic and easy to replay and test; it never reads a clock.
#[derive(Debug)]
pub struct Engine {
    grid: Grid,
    zones: HashMap<u64, Zone>,
    /// grid cell -> ids of zones registered in that cell
    cells: HashMap<u64, Vec<u64>>,
    /// zone id -> cells it is registered in
    covered: HashMap<u64, Vec<u64>>,
    /// zones too large to register by cell
    large: Vec<u64>,
    entities: HashMap<u64, EntityState>,
}

fn sort_events(events: &mut [Event]) {
    events.sort_by_key(|e| (e.kind, e.zone, e.entity));
}

impl Engine {
    /// A new engine. `precision` sets the grid used to find candidate zones:
    /// pick cells roughly as large as your typical zone (see
    /// [`Precision::for_radius_m`]). Results are exact for any precision; only speed changes.
    pub fn new(precision: Precision) -> Self {
        Engine {
            grid: Grid::new(precision),
            zones: HashMap::new(),
            cells: HashMap::new(),
            covered: HashMap::new(),
            large: Vec::new(),
            entities: HashMap::new(),
        }
    }

    /// The grid used for zone lookup.
    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    /// Number of zones.
    pub fn zone_count(&self) -> usize {
        self.zones.len()
    }

    /// Number of tracked entities.
    pub fn entity_count(&self) -> usize {
        self.entities.len()
    }

    /// Look a zone up by id.
    pub fn zone(&self, id: u64) -> Option<&Zone> {
        self.zones.get(&id)
    }

    fn unindex(&mut self, id: u64) {
        if let Some(cells) = self.covered.remove(&id) {
            for c in cells {
                if let Some(v) = self.cells.get_mut(&c) {
                    v.retain(|z| *z != id);
                    if v.is_empty() {
                        self.cells.remove(&c);
                    }
                }
            }
        }
        self.large.retain(|z| *z != id);
    }

    /// Add a zone. Adding an existing id replaces that zone; entities keep their
    /// state and are re-evaluated against the new shape on their next update.
    pub fn add_zone(&mut self, zone: Zone) -> Result<(), ZoneError> {
        zone.validate()?;
        let id = zone.id;
        self.unindex(id);

        let boxes = zone.shape.boxes();
        let total: u64 = boxes
            .iter()
            .map(|b| self.grid.bbox_cell_count(b[0], b[1], b[2], b[3]))
            .fold(0u64, |a, n| a.saturating_add(n));
        if total > MAX_COVER_CELLS {
            self.large.push(id);
        } else {
            let mut cells = Vec::with_capacity(total as usize);
            for b in &boxes {
                cells.extend(self.grid.cells_in_bbox(b[0], b[1], b[2], b[3]));
            }
            for &c in &cells {
                self.cells.entry(c).or_default().push(id);
            }
            self.covered.insert(id, cells);
        }
        self.zones.insert(id, zone);
        Ok(())
    }

    /// Remove a zone. Every entity that was inside gets an `Exit` event at `ts`.
    /// Returns `None` when no such zone exists.
    pub fn remove_zone(&mut self, id: u64, ts: u64) -> Option<Vec<Event>> {
        self.zones.remove(&id)?;
        self.unindex(id);
        let mut events = Vec::new();
        for (&entity, st) in self.entities.iter_mut() {
            if st.inside.remove(&id).is_some() {
                let (lat, lon, _) = st.last.unwrap_or((0.0, 0.0, ts));
                events.push(Event {
                    kind: EventKind::Exit,
                    entity,
                    zone: id,
                    ts,
                    lat,
                    lon,
                });
            }
        }
        sort_events(&mut events);
        Some(events)
    }

    /// Ids of every zone containing the point, sorted.
    pub fn zones_at(&self, lat: f64, lon: f64) -> Vec<u64> {
        let cell = self.grid.cell_of(lat, lon);
        let mut out: Vec<u64> = self
            .cells
            .get(&cell)
            .map(Vec::as_slice)
            .unwrap_or(&[])
            .iter()
            .chain(self.large.iter())
            .copied()
            .filter(|id| self.zones[id].shape.contains(lat, lon))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Ids of the zones an entity is currently inside, sorted.
    pub fn inside_of(&self, entity: u64) -> Vec<u64> {
        let mut v: Vec<u64> = self
            .entities
            .get(&entity)
            .map(|s| s.inside.keys().copied().collect())
            .unwrap_or_default();
        v.sort_unstable();
        v
    }

    /// Ids of the entities currently inside a zone, sorted.
    pub fn entities_in(&self, zone: u64) -> Vec<u64> {
        let mut v: Vec<u64> = self
            .entities
            .iter()
            .filter(|(_, s)| s.inside.contains_key(&zone))
            .map(|(id, _)| *id)
            .collect();
        v.sort_unstable();
        v
    }

    /// Report a new position for an entity and get the events it caused.
    ///
    /// Events come back as exits, then enters, then dwells, each ordered by zone id.
    /// An update older than the entity's latest one is ignored (returns no events),
    /// so out-of-order delivery cannot make an entity flap.
    pub fn update(
        &mut self,
        entity: u64,
        lat: f64,
        lon: f64,
        ts: u64,
    ) -> Result<Vec<Event>, UpdateError> {
        if !(lat.is_finite() && (-90.0..=90.0).contains(&lat)) {
            return Err(UpdateError::InvalidLatitude);
        }
        if !(lon.is_finite() && (-180.0..=180.0).contains(&lon)) {
            return Err(UpdateError::InvalidLongitude);
        }

        let mut events = Vec::new();
        let state = self.entities.entry(entity).or_default();
        if let Some((_, _, last_ts)) = state.last {
            if ts < last_ts {
                return Ok(events);
            }
        }
        let mk = |kind, zone| Event {
            kind,
            entity,
            zone,
            ts,
            lat,
            lon,
        };

        // 1. exits (an entity inside only leaves once it is past the zone's buffer)
        let zones = &self.zones;
        let left: Vec<u64> = state
            .inside
            .keys()
            .copied()
            .filter(|zid| match zones.get(zid) {
                Some(z) => z.shape.outside_distance_m(lat, lon) > z.exit_buffer_m,
                None => true,
            })
            .collect();
        for zid in left {
            state.inside.remove(&zid);
            events.push(mk(EventKind::Exit, zid));
        }

        // 2. enters, from the zones registered in this cell plus the oversized ones
        let cell = self.grid.cell_of(lat, lon);
        let candidates = self.cells.get(&cell).map(Vec::as_slice).unwrap_or(&[]);
        for &zid in candidates.iter().chain(self.large.iter()) {
            if state.inside.contains_key(&zid) {
                continue;
            }
            if self.zones[&zid].shape.contains(lat, lon) {
                state.inside.insert(
                    zid,
                    Presence {
                        entered_at: ts,
                        dwelled: false,
                    },
                );
                events.push(mk(EventKind::Enter, zid));
            }
        }

        // 3. dwell
        for (zid, p) in state.inside.iter_mut() {
            if p.dwelled {
                continue;
            }
            if let Some(d) = self.zones.get(zid).and_then(|z| z.dwell_s) {
                if ts.saturating_sub(p.entered_at) >= d {
                    p.dwelled = true;
                    events.push(mk(EventKind::Dwell, *zid));
                }
            }
        }

        state.last = Some((lat, lon, ts));
        sort_events(&mut events);
        Ok(events)
    }

    /// Process a stream of position reports and collect all events, in input order.
    /// Reports with invalid coordinates are skipped.
    pub fn feed<I>(&mut self, positions: I) -> Vec<Event>
    where
        I: IntoIterator<Item = Position>,
    {
        let mut all = Vec::new();
        for p in positions {
            if let Ok(ev) = self.update(p.entity, p.lat, p.lon, p.ts) {
                all.extend(ev);
            }
        }
        all
    }

    /// Fire due `Dwell` events for entities that are sitting still and have
    /// stopped reporting. `update` already handles dwell for reporting entities.
    pub fn tick(&mut self, now: u64) -> Vec<Event> {
        let mut events = Vec::new();
        for (&entity, st) in self.entities.iter_mut() {
            let (lat, lon, _) = match st.last {
                Some(l) => l,
                None => continue,
            };
            for (zid, p) in st.inside.iter_mut() {
                if p.dwelled {
                    continue;
                }
                if let Some(d) = self.zones.get(zid).and_then(|z| z.dwell_s) {
                    if now.saturating_sub(p.entered_at) >= d {
                        p.dwelled = true;
                        events.push(Event {
                            kind: EventKind::Dwell,
                            entity,
                            zone: *zid,
                            ts: now,
                            lat,
                            lon,
                        });
                    }
                }
            }
        }
        sort_events(&mut events);
        events
    }

    /// Stop tracking an entity. It gets an `Exit` event for every zone it was inside.
    pub fn remove_entity(&mut self, entity: u64, ts: u64) -> Vec<Event> {
        let mut events = Vec::new();
        if let Some(st) = self.entities.remove(&entity) {
            let (lat, lon, _) = st.last.unwrap_or((0.0, 0.0, ts));
            for zid in st.inside.keys() {
                events.push(Event {
                    kind: EventKind::Exit,
                    entity,
                    zone: *zid,
                    ts,
                    lat,
                    lon,
                });
            }
        }
        sort_events(&mut events);
        events
    }
}
