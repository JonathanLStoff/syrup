use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as BASE64;
use syrup_core::json::{self, Limits, Value, json};
use syrup_cryptography::ed25519::{PrivateKey, PublicKey};

/// Keeps a signature from being used for anything but a license.
const PURPOSE: &[u8] = b"syrup license 1\n";
const LIMITS: Limits = Limits {
    bytes: 64 << 10,
    depth: 4,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LicenseError {
    #[error("this is not a license")]
    Unreadable,
    #[error("the developer did not sign this license")]
    Signature,
    #[error("this license is for another product")]
    Product,
    #[error("this license is for another computer")]
    Machine,
}

/// What a customer may use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct License {
    pub product: String,
    /// The name or address of the customer, for the interface.
    pub owner: String,
    /// The computers that may use it. An empty list allows every computer.
    pub machines: Vec<String>,
    /// Names of extra features, which the product defines.
    pub features: Vec<String>,
    /// When it ends, to the second. `None` means never.
    pub expires: Option<SystemTime>,
}

impl License {
    /// A license for every computer that never ends.
    pub fn new(product: &str, owner: &str) -> Self {
        Self {
            product: product.to_owned(),
            owner: owner.to_owned(),
            machines: Vec::new(),
            features: Vec::new(),
            expires: None,
        }
    }

    pub fn for_machine(mut self, machine: &str) -> Self {
        self.machines.push(machine.to_owned());
        self
    }

    pub fn with_feature(mut self, feature: &str) -> Self {
        self.features.push(feature.to_owned());
        self
    }

    pub fn until(mut self, time: SystemTime) -> Self {
        self.expires = Some(time);
        self
    }

    pub fn has_feature(&self, feature: &str) -> bool {
        self.features.iter().any(|name| name == feature)
    }

    pub fn is_expired_at(&self, time: SystemTime) -> bool {
        self.expires.is_some_and(|end| time >= end)
    }

    /// Turns the license into text that customers can paste or open as a file. Only the developer
    /// does this, on a server or a computer of their own. Never ship the private key.
    pub fn sign(&self, key: &PrivateKey) -> String {
        let expires = self.expires.map(|time| {
            time.duration_since(UNIX_EPOCH)
                .map_or(0, |time| time.as_secs())
        });
        let content = json!({
            "product": self.product,
            "owner": self.owner,
            "machines": self.machines,
            "features": self.features,
            "expires": expires,
        })
        .to_string();
        let signature = key.sign(&[PURPOSE, content.as_bytes()].concat());
        format!("{}.{}", BASE64.encode(content), BASE64.encode(signature))
    }

    /// Reads a signed license. Spaces and line breaks do not matter.
    pub fn read(text: &str, key: &PublicKey) -> Result<Self, LicenseError> {
        if text.len() > LIMITS.bytes {
            return Err(LicenseError::Unreadable);
        }
        let text: String = text.split_whitespace().collect();
        let (content, signature) = text.split_once('.').ok_or(LicenseError::Unreadable)?;
        let decode = |text| BASE64.decode(text).map_err(|_| LicenseError::Unreadable);
        let content = decode(content)?;
        let signature = decode(signature)?
            .try_into()
            .map_err(|_| LicenseError::Unreadable)?;
        key.verify(&[PURPOSE, &content].concat(), &signature)
            .map_err(|_| LicenseError::Signature)?;
        let content = json::parse(&content, LIMITS).map_err(|_| LicenseError::Unreadable)?;
        Self::from_json(&content).ok_or(LicenseError::Unreadable)
    }

    fn from_json(content: &Value) -> Option<Self> {
        let text = |name: &str| content.get(name)?.as_str().map(str::to_owned);
        let list = |name: &str| -> Option<Vec<String>> {
            let values = content.get(name)?.as_array()?.iter();
            values
                .map(|value| value.as_str().map(str::to_owned))
                .collect()
        };
        let expires = match content.get("expires")? {
            Value::Null => None,
            seconds => Some(UNIX_EPOCH.checked_add(Duration::from_secs(seconds.as_u64()?))?),
        };
        Some(Self {
            product: text("product")?,
            owner: text("owner")?,
            machines: list("machines")?,
            features: list("features")?,
            expires,
        })
    }

    pub(crate) fn check(&self, product: &str, machine: &str) -> Result<(), LicenseError> {
        if self.product != product {
            return Err(LicenseError::Product);
        }
        if !self.machines.is_empty() && !self.machines.iter().any(|name| name == machine) {
            return Err(LicenseError::Machine);
        }
        Ok(())
    }
}
