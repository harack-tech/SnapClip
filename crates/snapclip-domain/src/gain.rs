use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use crate::DomainError;

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct LinearGain(f32);

impl<'de> Deserialize<'de> for LinearGain {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = f32::deserialize(deserializer)?;
        Self::new(value).map_err(D::Error::custom)
    }
}

impl LinearGain {
    pub fn new(value: f32) -> Result<Self, DomainError> {
        if !value.is_finite() || value < 0.0 {
            return Err(DomainError::InvalidGain);
        }
        Ok(Self(value))
    }

    pub const fn value(self) -> f32 {
        self.0
    }

    pub const fn unity() -> Self {
        Self(1.0)
    }
}
