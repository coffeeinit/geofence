/// What happened. The declaration order is the order events are returned in
/// within one update: exits first, then enters, then dwells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum EventKind {
    /// The entity left the zone (and is beyond the zone's exit buffer).
    Exit,
    /// The entity moved into the zone.
    Enter,
    /// The entity has stayed in the zone for the zone's dwell time. Fires once per visit.
    Dwell,
}

/// A geofence event.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct Event {
    /// What happened.
    pub kind: EventKind,
    /// Caller-chosen entity id (driver, vehicle, phone, ...).
    pub entity: u64,
    /// Id of the zone.
    pub zone: u64,
    /// Timestamp in seconds, as given by the caller.
    pub ts: u64,
    /// Latitude of the entity's latest known position.
    pub lat: f64,
    /// Longitude of the entity's latest known position.
    pub lon: f64,
}

/// One position report, for [`Engine::feed`](crate::Engine::feed).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Position {
    /// Entity id.
    pub entity: u64,
    /// Latitude in degrees.
    pub lat: f64,
    /// Longitude in degrees.
    pub lon: f64,
    /// Timestamp in seconds.
    pub ts: u64,
}

impl Position {
    /// Build a position report.
    pub const fn new(entity: u64, lat: f64, lon: f64, ts: u64) -> Self {
        Self {
            entity,
            lat,
            lon,
            ts,
        }
    }
}
