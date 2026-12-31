//! Canonical, offline codec for VRTc registry snapshot manifests.
//!
//! This crate verifies exact caller-supplied bytes. It does not fetch snapshots
//! or authenticate the publisher that supplied a manifest.

use std::collections::HashSet;
use std::fmt::{self, Write as _};

use serde::de::{DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};

/// Maximum exact integer shared by JSON consumers using IEEE-754 binary64.
const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;

/// Version 1 registry snapshot manifest. Field declaration order is canonical.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegistryManifest {
    pub registry: String,
    pub schema_version: u32,
    pub sha256: String,
    pub size_bytes: u64,
}

impl RegistryManifest {
    /// Build a manifest from the exact snapshot bytes supplied by the caller.
    pub fn from_snapshot(registry: &str, snapshot: &[u8]) -> Result<Self, String> {
        validate_registry(registry)?;
        let manifest = Self {
            registry: registry.to_owned(),
            schema_version: 1,
            sha256: sha256_hex(snapshot),
            size_bytes: u64::try_from(snapshot.len())
                .map_err(|_| "snapshot byte length exceeds u64".to_owned())?,
        };
        manifest.validate(registry)?;
        Ok(manifest)
    }

    /// Validate schema and registry-family constraints.
    pub fn validate(&self, expected_registry: &str) -> Result<(), String> {
        validate_registry(expected_registry)?;
        if self.schema_version != 1 {
            return Err("unsupported manifest schema_version".to_owned());
        }
        if self.registry != expected_registry {
            return Err(format!(
                "registry family does not match {expected_registry}"
            ));
        }
        if self.size_bytes > MAX_SAFE_INTEGER {
            return Err(
                "size_bytes exceeds the version 1 cross-language safe integer limit".to_owned(),
            );
        }
        if self.sha256.len() != 64
            || !self
                .sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err("sha256 must be 64 lowercase hexadecimal characters".to_owned());
        }
        Ok(())
    }

    /// Serialize using the shared v1 byte-level contract.
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, String> {
        self.validate(&self.registry)?;
        let mut bytes = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        bytes.push(b'\n');
        Ok(bytes)
    }
}

/// Parse a manifest, reject duplicate JSON members, and verify exact snapshot bytes.
pub fn parse_and_verify(
    input: &[u8],
    expected_registry: &str,
    snapshot: &[u8],
) -> Result<RegistryManifest, String> {
    validate_registry(expected_registry)?;
    reject_duplicate_members(input)?;
    let manifest: RegistryManifest =
        serde_json::from_slice(input).map_err(|error| format!("invalid manifest: {error}"))?;
    manifest.validate(expected_registry)?;
    let expected = RegistryManifest::from_snapshot(expected_registry, snapshot)?;
    if manifest.sha256 != expected.sha256 || manifest.size_bytes != expected.size_bytes {
        return Err("snapshot fingerprint or byte length does not match".to_owned());
    }
    Ok(manifest)
}

fn validate_registry(registry: &str) -> Result<(), String> {
    if matches!(registry, "ipv4" | "ipv6") {
        Ok(())
    } else {
        Err(format!("unsupported registry family: {registry}"))
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut output = String::with_capacity(64);
    for byte in digest {
        write!(&mut output, "{byte:02x}").expect("writing to String cannot fail");
    }
    output
}

fn reject_duplicate_members(input: &[u8]) -> Result<(), String> {
    let mut deserializer = serde_json::Deserializer::from_slice(input);
    UniqueJson
        .deserialize(&mut deserializer)
        .map_err(|error| format!("invalid JSON structure: {error}"))?;
    deserializer
        .end()
        .map_err(|error| format!("invalid JSON structure: {error}"))
}

struct UniqueJson;

impl<'de> DeserializeSeed<'de> for UniqueJson {
    type Value = ();

    fn deserialize<D>(self, deserializer: D) -> Result<(), D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(UniqueJsonVisitor)
    }
}

struct UniqueJsonVisitor;

impl<'de> Visitor<'de> for UniqueJsonVisitor {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value without duplicate object members")
    }

    fn visit_bool<E>(self, _value: bool) -> Result<(), E>
    where
        E: serde::de::Error,
    {
        Ok(())
    }

    fn visit_i64<E>(self, _value: i64) -> Result<(), E>
    where
        E: serde::de::Error,
    {
        Ok(())
    }

    fn visit_u64<E>(self, _value: u64) -> Result<(), E>
    where
        E: serde::de::Error,
    {
        Ok(())
    }

    fn visit_f64<E>(self, _value: f64) -> Result<(), E>
    where
        E: serde::de::Error,
    {
        Ok(())
    }

    fn visit_str<E>(self, _value: &str) -> Result<(), E>
    where
        E: serde::de::Error,
    {
        Ok(())
    }

    fn visit_string<E>(self, _value: String) -> Result<(), E>
    where
        E: serde::de::Error,
    {
        Ok(())
    }

    fn visit_unit<E>(self) -> Result<(), E>
    where
        E: serde::de::Error,
    {
        Ok(())
    }

    fn visit_none<E>(self) -> Result<(), E>
    where
        E: serde::de::Error,
    {
        Ok(())
    }

    fn visit_seq<A>(self, mut sequence: A) -> Result<(), A::Error>
    where
        A: SeqAccess<'de>,
    {
        while sequence.next_element_seed(UniqueJson)?.is_some() {}
        Ok(())
    }

    fn visit_map<A>(self, mut map: A) -> Result<(), A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut names = HashSet::new();
        while let Some(name) = map.next_key::<String>()? {
            if !names.insert(name.clone()) {
                return Err(serde::de::Error::custom(format!(
                    "duplicate JSON object member: {name}"
                )));
            }
            map.next_value_seed(UniqueJson)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSV: &[u8] = b"Address Block,Name,Destination,Globally Reachable,Forwardable,Reserved-by-Protocol\n192.0.0.0/24,Example,False,False,False,False\n";
    const FIXTURE: &[u8] =
        include_bytes!("../../../tests/fixtures/registry-manifests/v1/ipv4.json");

    #[test]
    fn rust_writer_matches_shared_ipv4_fixture() {
        let manifest = RegistryManifest::from_snapshot("ipv4", CSV).expect("valid snapshot");
        assert_eq!(manifest.size_bytes, 128);
        assert_eq!(
            manifest.to_canonical_bytes().expect("canonical bytes"),
            FIXTURE
        );
    }

    #[test]
    fn rust_consumer_verifies_shared_ipv4_fixture() {
        let manifest = parse_and_verify(FIXTURE, "ipv4", CSV).expect("valid fixture");
        assert_eq!(manifest.registry, "ipv4");
        assert_eq!(manifest.schema_version, 1);
    }

    #[test]
    fn rejects_duplicate_json_members() {
        let duplicate = br#"{"registry":"ipv4","registry":"ipv4","schema_version":1,"sha256":"9a7ec236aa517f43e4bb555f7f2c8139055df3abdbc77cdf3d69e375426bd632","size_bytes":128}"#;
        assert!(parse_and_verify(duplicate, "ipv4", CSV)
            .expect_err("duplicate member must fail")
            .contains("duplicate JSON object member"));
    }

    #[test]
    fn rejects_family_and_fingerprint_mismatches() {
        assert!(parse_and_verify(FIXTURE, "ipv6", CSV).is_err());
        assert!(parse_and_verify(FIXTURE, "ipv4", b"different bytes").is_err());
    }

    #[test]
    fn accepts_maximum_cross_language_safe_byte_length() {
        let manifest = RegistryManifest {
            registry: "ipv4".to_owned(),
            schema_version: 1,
            sha256: "a".repeat(64),
            size_bytes: MAX_SAFE_INTEGER,
        };
        assert!(manifest.validate("ipv4").is_ok());
    }

    #[test]
    fn rejects_byte_length_above_cross_language_safe_limit() {
        let manifest = RegistryManifest {
            registry: "ipv4".to_owned(),
            schema_version: 1,
            sha256: "a".repeat(64),
            size_bytes: MAX_SAFE_INTEGER + 1,
        };
        assert!(
            manifest
                .validate("ipv4")
                .unwrap_err()
                .contains("safe integer")
        );
    }

    #[test]
    fn rejects_unknown_fields() {
        let unknown = br#"{"registry":"ipv4","schema_version":1,"sha256":"9a7ec236aa517f43e4bb555f7f2c8139055df3abdbc77cdf3d69e375426bd632","size_bytes":128,"extra":true}"#;
        assert!(parse_and_verify(unknown, "ipv4", CSV).is_err());
    }
}
