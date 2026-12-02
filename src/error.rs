use core::fmt;

/// Why a zone could not be added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneError {
    /// The shape is malformed; the message says why.
    InvalidShape(&'static str),
    /// `exit_buffer_m` is negative, NaN or infinite.
    InvalidBuffer,
}

impl fmt::Display for ZoneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ZoneError::InvalidShape(why) => write!(f, "invalid zone shape: {why}"),
            ZoneError::InvalidBuffer => f.write_str("exit buffer must be a finite number >= 0"),
        }
    }
}

impl std::error::Error for ZoneError {}

/// Why a position update was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateError {
    /// Latitude is NaN, infinite or outside `-90.0..=90.0`.
    InvalidLatitude,
    /// Longitude is NaN, infinite or outside `-180.0..=180.0`.
    InvalidLongitude,
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UpdateError::InvalidLatitude => {
                f.write_str("latitude must be a finite number in -90..=90")
            }
            UpdateError::InvalidLongitude => {
                f.write_str("longitude must be a finite number in -180..=180")
            }
        }
    }
}

impl std::error::Error for UpdateError {}
