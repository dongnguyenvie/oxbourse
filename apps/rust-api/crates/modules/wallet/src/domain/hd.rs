//! HD deposit addresses (WAL-10): the extended public key of the deposit chain node
//! `m/44'/60'/1'/0` (BIP-32, BIP-44 coin 60) and the EVM address of its child `<index>`. Only the
//! public half: nothing here can sign (SEC-5).

use std::fmt;

use aws_lc_rs::{digest, hmac};
use k256::elliptic_curve::PrimeField;
use k256::elliptic_curve::sec1::ToEncodedPoint;
use k256::{FieldBytes, ProjectivePoint, PublicKey, Scalar};
use sha3::{Digest, Keccak256};

use super::checksum_address;

/// The first hardened index (BIP-32): an xpub derives only the indexes below it.
pub const HARDENED: u32 = 0x8000_0000;

/// The depth of the deposit chain node `m/44'/60'/1'/0` (WAL-10).
pub const DEPOSIT_NODE_DEPTH: u8 = 4;

/// Version bytes of a mainnet (`xpub`) and a testnet (`tpub`) extended public key.
const VERSIONS: [[u8; 4]; 2] = [[0x04, 0x88, 0xb2, 0x1e], [0x04, 0x35, 0x87, 0xcf]];

const BASE58: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

/// Why an extended public key or a derivation was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HdError(pub &'static str);

impl fmt::Display for HdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for HdError {}

/// The deposit chain node's public key and chain code, parsed from `WALLET_DEPOSIT_XPUB`.
#[derive(Clone, PartialEq, Eq)]
pub struct DepositKeys {
    key: PublicKey,
    chain_code: [u8; 32],
}

impl fmt::Debug for DepositKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DepositKeys")
    }
}

impl DepositKeys {
    /// Parses a Base58Check `xpub` / `tpub` (78 bytes + 4 checksum bytes) of depth
    /// [`DEPOSIT_NODE_DEPTH`]; a private key (`xprv`), a bad checksum, another depth or a point
    /// off the curve is refused.
    pub fn parse(xpub: &str) -> Result<Self, HdError> {
        let raw = base58_decode(xpub.trim()).ok_or(HdError("not base58"))?;
        if raw.len() != 82 {
            return Err(HdError("not 82 bytes"));
        }
        let (body, check) = raw.split_at(78);
        let sum = double_sha256(body);
        if sum.get(..4) != Some(check) {
            return Err(HdError("bad checksum"));
        }
        if !VERSIONS.iter().any(|v| body.get(..4) == Some(v.as_slice())) {
            return Err(HdError("not an xpub or tpub"));
        }
        if body.get(4) != Some(&DEPOSIT_NODE_DEPTH) {
            return Err(HdError("not the key of m/44'/60'/1'/0 (depth 4)"));
        }
        let mut chain_code = [0u8; 32];
        chain_code.copy_from_slice(body.get(13..45).ok_or(HdError("short"))?);
        let key = PublicKey::from_sec1_bytes(body.get(45..78).ok_or(HdError("short"))?)
            .map_err(|_| HdError("public key not on the curve"))?;
        Ok(Self { key, chain_code })
    }

    /// The EIP-55 address of child `index` (BIP-32 CKDpub, non-hardened): the last 20 bytes of
    /// `keccak256` of the uncompressed child key without its `0x04` prefix.
    pub fn address(&self, index: u32) -> Result<String, HdError> {
        if index >= HARDENED {
            return Err(HdError("index is not below 2^31"));
        }
        let mut data = Vec::with_capacity(37);
        data.extend_from_slice(self.key.to_encoded_point(true).as_bytes());
        data.extend_from_slice(&index.to_be_bytes());
        let k = hmac::Key::new(hmac::HMAC_SHA512, &self.chain_code);
        let tag = hmac::sign(&k, &data);
        let mut il = [0u8; 32];
        il.copy_from_slice(tag.as_ref().get(..32).ok_or(HdError("short hmac"))?);
        let il: Option<Scalar> = Scalar::from_repr(FieldBytes::from(il)).into();
        // BIP-32: IL ≥ n or a child at infinity makes the index invalid; the allocator moves on.
        let il = il.ok_or(HdError("IL out of range"))?;
        let child = ProjectivePoint::GENERATOR * il + self.key.to_projective();
        let child = PublicKey::from_affine(k256::AffinePoint::from(child))
            .map_err(|_| HdError("child at infinity"))?;
        let point = child.to_encoded_point(false);
        let hash = Keccak256::digest(point.as_bytes().get(1..).ok_or(HdError("short point"))?);
        let mut addr = [0u8; 20];
        addr.copy_from_slice(hash.get(12..).ok_or(HdError("short hash"))?);
        Ok(checksum_address(&addr))
    }
}

fn double_sha256(data: &[u8]) -> Vec<u8> {
    let once = digest::digest(&digest::SHA256, data);
    digest::digest(&digest::SHA256, once.as_ref())
        .as_ref()
        .to_vec()
}

/// Base58 (Bitcoin alphabet) to bytes; a leading `1` is a leading zero byte.
fn base58_decode(s: &str) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::with_capacity(s.len());
    for c in s.bytes() {
        let mut carry = u32::try_from(BASE58.iter().position(|&a| a == c)?).ok()?;
        for b in out.iter_mut().rev() {
            carry += u32::from(*b) * 58;
            *b = (carry & 0xff) as u8;
            carry >>= 8;
        }
        while carry > 0 {
            out.insert(0, (carry & 0xff) as u8);
            carry >>= 8;
        }
    }
    let zeros = s.bytes().take_while(|&c| c == b'1').count();
    let mut full = vec![0u8; zeros];
    full.extend(out);
    Some(full)
}

#[cfg(test)]
mod tests {
    /// The dev xpub of `.env.example`.
    const DEV_XPUB: &str = "xpub6EFHUEbYV13535ChA9yg5xZTWowwFCmFoWnhLbwkd91xHoirGu89GTZwBSUBnBpFeY5EV2cgof8yuyDnkeGALcD8DgGYJSiQfkxKpunWTX1";

    #[tokio::test]
    async fn xpub_matches_mock_signer() {
        use oxb_infra_signer::{KeyRef, Signer, mock::MockSigner};
        let keys = super::DepositKeys::parse(DEV_XPUB).unwrap();
        let signer = MockSigner::new().unwrap();
        for i in [0u32, 1, 2, 19, 1000, 0x7fff_ffff] {
            assert_eq!(
                keys.address(i).unwrap().to_lowercase(),
                signer.address(KeyRef::Deposit(i)).await.unwrap().to_hex(),
                "index {i}"
            );
        }
    }

    /// Base58Check of `body` (the test's own encoder: the module only decodes).
    fn encode(body: &[u8]) -> String {
        let mut raw = body.to_vec();
        raw.extend_from_slice(&super::double_sha256(body)[..4]);
        let zeros = raw.iter().take_while(|b| **b == 0).count();
        let mut digits: Vec<u8> = Vec::new();
        for byte in &raw {
            let mut carry = u32::from(*byte);
            for d in digits.iter_mut() {
                carry += u32::from(*d) << 8;
                *d = (carry % 58) as u8;
                carry /= 58;
            }
            while carry > 0 {
                digits.push((carry % 58) as u8);
                carry /= 58;
            }
        }
        let mut out = "1".repeat(zeros);
        out.extend(
            digits
                .iter()
                .rev()
                .map(|d| super::BASE58[*d as usize] as char),
        );
        out
    }

    fn dev_body() -> Vec<u8> {
        let raw = super::base58_decode(DEV_XPUB).unwrap();
        raw[..78].to_vec()
    }

    #[test]
    fn xpub_refusals() {
        use super::{DepositKeys, HARDENED, HdError};
        // the encoder round-trips the dev key
        assert_eq!(encode(&dev_body()), DEV_XPUB);
        // a private key: the xprv version bytes (SEC-5)
        let mut xprv = dev_body();
        xprv[..4].copy_from_slice(&[0x04, 0x88, 0xad, 0xe4]);
        assert_eq!(
            DepositKeys::parse(&encode(&xprv)),
            Err(HdError("not an xpub or tpub"))
        );
        // a bad checksum: the last character changed
        let mut bad = DEV_XPUB.to_owned();
        let last = bad.pop().unwrap();
        bad.push(if last == '1' { '2' } else { '1' });
        assert!(DepositKeys::parse(&bad).is_err(), "bad checksum accepted");
        // another depth than m/44'/60'/1'/0 (WAL-10)
        let mut deep = dev_body();
        deep[4] = 5;
        assert_eq!(
            DepositKeys::parse(&encode(&deep)),
            Err(HdError("not the key of m/44'/60'/1'/0 (depth 4)"))
        );
        // not base58, and a hardened index
        assert_eq!(DepositKeys::parse("0OIl"), Err(HdError("not base58")));
        let keys = DepositKeys::parse(DEV_XPUB).unwrap();
        assert!(keys.address(HARDENED - 1).is_ok());
        assert_eq!(
            keys.address(HARDENED),
            Err(HdError("index is not below 2^31"))
        );
    }
}
