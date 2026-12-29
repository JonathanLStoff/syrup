use std::fmt;
use std::hash::{BuildHasher, Hasher, RandomState};

const FIRST_RESERVED: u32 = 0x0FFF_FF00;

/// The random number of 28 bits by which a device is known until it restarts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Muid(u32);

impl Muid {
    /// Addresses every device.
    pub const BROADCAST: Self = Self(0x0FFF_FFFF);

    /// Returns `None` if the number needs more than 28 bits.
    pub const fn new(number: u32) -> Option<Self> {
        if number > Self::BROADCAST.0 {
            return None;
        }
        Some(Self(number))
    }

    pub fn random() -> Self {
        let number = RandomState::new().build_hasher().finish();
        Self((number % u64::from(FIRST_RESERVED)) as u32)
    }

    pub const fn number(self) -> u32 {
        self.0
    }
}

impl fmt::Display for Muid {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:07X}", self.0)
    }
}
