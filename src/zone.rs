use crate::error::ZoneError;
use crate::shape::Shape;

/// A named area the engine watches.
///
/// Build one with [`Zone::circle`], [`Zone::rect`] or [`Zone::polygon`], then
/// tune it with [`with_exit_buffer`](Zone::with_exit_buffer) and
/// [`with_dwell`](Zone::with_dwell).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct Zone {
    /// Caller-chosen id. Adding a zone with an existing id replaces it.
    pub id: u64,
    /// The geometry.
    pub shape: Shape,
    /// GPS-jitter guard. An entity that is already inside only counts as having
    /// left once it is more than this many meters outside the boundary.
    /// Entering still happens exactly at the boundary. `0.0` disables it.
    pub exit_buffer_m: f64,
    /// When set, a `Dwell` event fires once an entity has been inside for this many seconds.
    pub dwell_s: Option<u64>,
}

impl Zone {
    /// A zone from any shape, with no exit buffer and no dwell event.
    pub fn new(id: u64, shape: Shape) -> Self {
        Zone {
            id,
            shape,
            exit_buffer_m: 0.0,
            dwell_s: None,
        }
    }

    /// A circular zone.
    pub fn circle(id: u64, lat: f64, lon: f64, radius_m: f64) -> Self {
        Self::new(id, Shape::Circle { lat, lon, radius_m })
    }

    /// A rectangular lat/lon zone.
    pub fn rect(id: u64, lat_min: f64, lat_max: f64, lon_min: f64, lon_max: f64) -> Self {
        Self::new(
            id,
            Shape::Rect {
                lat_min,
                lat_max,
                lon_min,
                lon_max,
            },
        )
    }

    /// A polygon zone from `(lat, lon)` vertices.
    pub fn polygon(id: u64, outer: Vec<(f64, f64)>) -> Self {
        Self::new(
            id,
            Shape::Polygon {
                outer,
                holes: Vec::new(),
            },
        )
    }

    /// Cut holes out of a polygon zone. Has no effect on other shapes.
    pub fn with_holes(mut self, holes: Vec<Vec<(f64, f64)>>) -> Self {
        if let Shape::Polygon { holes: h, .. } = &mut self.shape {
            *h = holes;
        }
        self
    }

    /// Set the exit buffer in meters (see [`Zone::exit_buffer_m`]).
    pub fn with_exit_buffer(mut self, meters: f64) -> Self {
        self.exit_buffer_m = meters;
        self
    }

    /// Fire a `Dwell` event after this many seconds inside.
    pub fn with_dwell(mut self, seconds: u64) -> Self {
        self.dwell_s = Some(seconds);
        self
    }

    pub(crate) fn validate(&self) -> Result<(), ZoneError> {
        if !(self.exit_buffer_m.is_finite() && self.exit_buffer_m >= 0.0) {
            return Err(ZoneError::InvalidBuffer);
        }
        self.shape.validate()
    }
}
