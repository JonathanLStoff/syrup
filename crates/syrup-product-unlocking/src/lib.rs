//! Unlocks a product with a license that the developer signed.
//!
//! The developer keeps the private key and signs a [`License`] for each customer. The product only
//! has the public key, so it can check a license without a connection but cannot make one. Once a
//! license is stored, the product stays unlocked offline for as long as the license says.
//!
//! ```
//! use syrup_cryptography::ed25519::PrivateKey;
//! use syrup_product_unlocking::{License, OnlineUnlockStatus, Settings, Status};
//!
//! # let folder = std::env::temp_dir().join(format!("syrup-doc-{}", std::process::id()));
//! # let key = PrivateKey::generate()?;
//! let mut unlock = OnlineUnlockStatus::open(Settings {
//!     product: "com.example.synth".to_owned(),
//!     key: key.public_key(),
//!     folder: folder.clone(),
//!     machine: None,
//! })?;
//! let license = License::new("com.example.synth", "Ada").for_machine(unlock.machine());
//! unlock.unlock(&license.sign(&key))?;
//! assert_eq!(unlock.status(), Status::Unlocked);
//! # std::fs::remove_dir_all(folder)?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
#![forbid(unsafe_code)]

mod license;
mod server;
mod status;

pub use license::{License, LicenseError};
pub use server::{Server, ServerError, UnlockRequest};
pub use status::{OnlineUnlockStatus, Settings, Status, UnlockError, Unlocked};
