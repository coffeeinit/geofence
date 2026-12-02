//! Zone shapes: containment, distance to the boundary, and index boxes.

use core::f64::consts::{FRAC_PI_2, PI};

use geoidx::{distance_m, EARTH_RADIUS_M};

use crate::error::ZoneError;

const M_PER_DEG: f64 = EARTH_RADIUS_M * PI / 180.0;

/// The geometry of a zone. All coordinates are `(lat, lon)` in degrees.
///
/// Rectangles and polygons must not cross the antimeridian (split such a zone in
/// two). Polygon containment is planar in lat/lon, which is accurate for zones up
/// to city or region size. Circles use true great-circle distance.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum Shape {
    /// Everything within `radius_m` meters of a center.
    Circle {
        /// Center latitude.
        lat: f64,
        /// Center longitude.
        lon: f64,
        /// Radius in meters, `> 0`.
        radius_m: f64,
    },
    /// An axis-aligned lat/lon box.
    Rect {
        /// Southern edge.
        lat_min: f64,
        /// Northern edge.
        lat_max: f64,
        /// Western edge.
        lon_min: f64,
        /// Eastern edge.
        lon_max: f64,
    },
    /// A polygon with optional holes. Rings may be open or closed.
    Polygon {
        /// Outer ring, at least 3 vertices.
        outer: Vec<(f64, f64)>,
        /// Holes cut out of the polygon, each at least 3 vertices.
        holes: Vec<Vec<(f64, f64)>>,
    },
}

fn valid(lat: f64, lon: f64) -> bool {
    lat.is_finite()
        && lon.is_finite()
        && (-90.0..=90.0).contains(&lat)
        && (-180.0..=180.0).contains(&lon)
}

fn check_ring(ring: &[(f64, f64)]) -> Result<(), ZoneError> {
    if ring.len() < 3 {
        return Err(ZoneError::InvalidShape(
            "a polygon ring needs at least 3 vertices",
        ));
    }
    if ring.iter().any(|&(la, lo)| !valid(la, lo)) {
        return Err(ZoneError::InvalidShape(
            "polygon vertex outside lat/lon range",
        ));
    }
    Ok(())
}

fn ring_lon_span(ring: &[(f64, f64)]) -> f64 {
    let lo = ring.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let hi = ring.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    hi - lo
}

/// Ray casting in the lat/lon plane.
fn in_ring(lat: f64, lon: f64, ring: &[(f64, f64)]) -> bool {
    let mut inside = false;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let (yi, xi) = ring[i];
        let (yj, xj) = ring[j];
        if (yi > lat) != (yj > lat) && lon < (xj - xi) * (lat - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn wrap_dlon(d: f64) -> f64 {
    if d > 180.0 {
        d - 360.0
    } else if d < -180.0 {
        d + 360.0
    } else {
        d
    }
}

/// Meters from `(lat, lon)` to the nearest edge of a ring (local flat projection).
fn dist_to_ring_m(lat: f64, lon: f64, ring: &[(f64, f64)]) -> f64 {
    let k = lat.to_radians().cos();
    let proj = |(la, lo): (f64, f64)| (wrap_dlon(lo - lon) * k * M_PER_DEG, (la - lat) * M_PER_DEG);
    let mut best = f64::INFINITY;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let (ax, ay) = proj(ring[j]);
        let (bx, by) = proj(ring[i]);
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = dx * dx + dy * dy;
        let t = if len2 == 0.0 {
            0.0
        } else {
            (-(ax * dx + ay * dy) / len2).clamp(0.0, 1.0)
        };
        best = best.min((ax + t * dx).hypot(ay + t * dy));
        j = i;
    }
    best
}

impl Shape {
    /// Check that the shape is well formed.
    pub fn validate(&self) -> Result<(), ZoneError> {
        match self {
            Shape::Circle { lat, lon, radius_m } => {
                if !valid(*lat, *lon) {
                    return Err(ZoneError::InvalidShape(
                        "circle center outside lat/lon range",
                    ));
                }
                if !(radius_m.is_finite() && *radius_m > 0.0) {
                    return Err(ZoneError::InvalidShape(
                        "circle radius must be a finite number > 0",
                    ));
                }
            }
            Shape::Rect {
                lat_min,
                lat_max,
                lon_min,
                lon_max,
            } => {
                if !valid(*lat_min, *lon_min) || !valid(*lat_max, *lon_max) {
                    return Err(ZoneError::InvalidShape(
                        "rectangle corner outside lat/lon range",
                    ));
                }
                if lat_min > lat_max || lon_min > lon_max {
                    return Err(ZoneError::InvalidShape(
                        "rectangle needs min <= max (split zones that cross the antimeridian)",
                    ));
                }
            }
            Shape::Polygon { outer, holes } => {
                check_ring(outer)?;
                for h in holes {
                    check_ring(h)?;
                }
                if ring_lon_span(outer) > 180.0 {
                    return Err(ZoneError::InvalidShape(
                        "polygon spans more than 180 degrees of longitude (split zones that cross the antimeridian)",
                    ));
                }
            }
        }
        Ok(())
    }

    /// True when the point is inside the shape (boundary counts as inside for circles and rectangles).
    pub fn contains(&self, lat: f64, lon: f64) -> bool {
        match self {
            Shape::Circle {
                lat: clat,
                lon: clon,
                radius_m,
            } => distance_m(lat, lon, *clat, *clon) <= *radius_m,
            Shape::Rect {
                lat_min,
                lat_max,
                lon_min,
                lon_max,
            } => (*lat_min..=*lat_max).contains(&lat) && (*lon_min..=*lon_max).contains(&lon),
            Shape::Polygon { outer, holes } => {
                in_ring(lat, lon, outer) && !holes.iter().any(|h| in_ring(lat, lon, h))
            }
        }
    }

    /// Meters from the point to the shape: `0.0` when inside, otherwise the
    /// distance to the nearest boundary.
    pub fn outside_distance_m(&self, lat: f64, lon: f64) -> f64 {
        match self {
            Shape::Circle {
                lat: clat,
                lon: clon,
                radius_m,
            } => (distance_m(lat, lon, *clat, *clon) - *radius_m).max(0.0),
            Shape::Rect {
                lat_min,
                lat_max,
                lon_min,
                lon_max,
            } => {
                let dlat = (*lat_min - lat).max(0.0).max(lat - *lat_max);
                let dlon = (*lon_min - lon).max(0.0).max(lon - *lon_max);
                (dlat * M_PER_DEG).hypot(dlon * M_PER_DEG * lat.to_radians().cos())
            }
            Shape::Polygon { outer, holes } => {
                if self.contains(lat, lon) {
                    return 0.0;
                }
                // Outside the polygon: either beyond the outer ring or inside a hole.
                // Either way the nearest boundary is the nearest edge of any ring.
                holes
                    .iter()
                    .map(|h| dist_to_ring_m(lat, lon, h))
                    .fold(dist_to_ring_m(lat, lon, outer), f64::min)
            }
        }
    }

    /// Non-antimeridian-crossing lat/lon boxes `[lat_min, lat_max, lon_min, lon_max]`
    /// that together cover the shape. Used to register the zone in the grid.
    pub(crate) fn boxes(&self) -> Vec<[f64; 4]> {
        match self {
            Shape::Circle { lat, lon, radius_m } => {
                let ang = radius_m / EARTH_RADIUS_M;
                if ang >= FRAC_PI_2 {
                    return vec![[-90.0, 90.0, -180.0, 180.0]];
                }
                let pad = 1e-9;
                let lat_r = lat.to_radians();
                let lo = lat_r - ang;
                let hi = lat_r + ang;
                let lat_lo = (lo.to_degrees() - pad).max(-90.0);
                let lat_hi = (hi.to_degrees() + pad).min(90.0);
                if hi >= FRAC_PI_2 || lo <= -FRAC_PI_2 {
                    return vec![[lat_lo, lat_hi, -180.0, 180.0]]; // a pole is inside the circle
                }
                let dlon = (ang.sin() / lat_r.cos()).min(1.0).asin().to_degrees() + pad;
                let (a, b) = (lon - dlon, lon + dlon);
                if dlon >= 180.0 {
                    vec![[lat_lo, lat_hi, -180.0, 180.0]]
                } else if a < -180.0 {
                    vec![
                        [lat_lo, lat_hi, a + 360.0, 180.0],
                        [lat_lo, lat_hi, -180.0, b],
                    ]
                } else if b > 180.0 {
                    vec![
                        [lat_lo, lat_hi, a, 180.0],
                        [lat_lo, lat_hi, -180.0, b - 360.0],
                    ]
                } else {
                    vec![[lat_lo, lat_hi, a, b]]
                }
            }
            Shape::Rect {
                lat_min,
                lat_max,
                lon_min,
                lon_max,
            } => {
                vec![[*lat_min, *lat_max, *lon_min, *lon_max]]
            }
            Shape::Polygon { outer, .. } => {
                let mut b = [
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                ];
                for &(la, lo) in outer {
                    b[0] = b[0].min(la);
                    b[1] = b[1].max(la);
                    b[2] = b[2].min(lo);
                    b[3] = b[3].max(lo);
                }
                vec![b]
            }
        }
    }
}
