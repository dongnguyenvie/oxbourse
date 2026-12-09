//! EIP-1559 encoding (RLP), the signing hash, and the signed transaction both drivers assemble from
//! a secp256k1 signature, so a remote answer is checked against the transaction the wallet asked
//! for (EIP-2718 type 2, EIP-1559).

use k256::ecdsa::{RecoveryId, Signature, VerifyingKey};
use sha3::{Digest, Keccak256};

use crate::{Address, Eip1559Tx, Result, SignedTx, SignerError};

const TX_TYPE: u8 = 0x02;

pub(crate) fn keccak256(data: &[u8]) -> [u8; 32] {
    Keccak256::digest(data).into()
}

/// The address of a public key: the last 20 bytes of Keccak-256 of its uncompressed point.
pub(crate) fn address_of(key: &VerifyingKey) -> Address {
    let point = key.to_encoded_point(false);
    let hash = keccak256(&point.as_bytes()[1..]);
    let mut out = [0u8; 20];
    out.copy_from_slice(&hash[12..]);
    Address(out)
}

/// The hash the key signs: `keccak256(0x02 || rlp([chain_id, nonce, max_priority_fee_per_gas,
/// max_fee_per_gas, gas_limit, to, value, data, access_list]))`.
pub fn signing_hash(tx: &Eip1559Tx) -> [u8; 32] {
    let mut payload = Vec::new();
    fields(&mut payload, tx);
    let mut out = vec![TX_TYPE];
    list(&mut out, &payload);
    keccak256(&out)
}

/// Assembles the signed raw transaction from a signature `(y_parity, r, s)` and checks it: `s` must
/// be low (EIP-2) and the signature must recover to `expected_from` over [`signing_hash`].
pub fn signed_raw(
    tx: &Eip1559Tx,
    y_parity: bool,
    r: &[u8; 32],
    s: &[u8; 32],
    expected_from: Address,
) -> Result<SignedTx> {
    let sig = Signature::from_scalars(*r, *s)
        .map_err(|e| SignerError::Backend(format!("signature: {e}")))?;
    if sig.normalize_s().is_some() {
        return Err(SignerError::Backend("signature: high s (EIP-2)".into()));
    }
    let hash = signing_hash(tx);
    let recid = RecoveryId::new(y_parity, false);
    let key = VerifyingKey::recover_from_prehash(&hash, &sig, recid)
        .map_err(|e| SignerError::Backend(format!("signature: {e}")))?;
    let from = address_of(&key);
    if from != expected_from {
        return Err(SignerError::Backend(format!(
            "signature recovers to {from}, expected {expected_from}"
        )));
    }

    let mut payload = Vec::new();
    fields(&mut payload, tx);
    uint(&mut payload, u128::from(y_parity));
    bytes(&mut payload, strip_zeros(r));
    bytes(&mut payload, strip_zeros(s));
    let mut raw = vec![TX_TYPE];
    list(&mut raw, &payload);
    let hash = keccak256(&raw);
    Ok(SignedTx { from, raw, hash })
}

fn fields(out: &mut Vec<u8>, tx: &Eip1559Tx) {
    uint(out, u128::from(tx.chain_id));
    uint(out, u128::from(tx.nonce));
    uint(out, tx.max_priority_fee_per_gas);
    uint(out, tx.max_fee_per_gas);
    uint(out, u128::from(tx.gas_limit));
    bytes(out, tx.to.as_bytes());
    uint(out, tx.value);
    bytes(out, &tx.data);
    // Empty access list.
    list(out, &[]);
}

fn strip_zeros(b: &[u8]) -> &[u8] {
    let first = b.iter().position(|&x| x != 0).unwrap_or(b.len());
    &b[first..]
}

/// An RLP integer: big-endian without leading zeros, 0 is the empty string.
fn uint(out: &mut Vec<u8>, v: u128) {
    let be = v.to_be_bytes();
    bytes(out, strip_zeros(&be));
}

/// An RLP byte string.
fn bytes(out: &mut Vec<u8>, b: &[u8]) {
    if b.len() == 1 && b[0] < 0x80 {
        out.push(b[0]);
    } else {
        header(out, 0x80, b.len());
        out.extend_from_slice(b);
    }
}

/// An RLP list around an encoded payload.
fn list(out: &mut Vec<u8>, payload: &[u8]) {
    header(out, 0xc0, payload.len());
    out.extend_from_slice(payload);
}

fn header(out: &mut Vec<u8>, offset: u8, len: usize) {
    if len < 56 {
        // len < 56 fits in a u8.
        out.push(offset + len as u8);
    } else {
        let be = (len as u64).to_be_bytes();
        let len_bytes = strip_zeros(&be);
        // At most 8 length bytes.
        out.push(offset + 55 + len_bytes.len() as u8);
        out.extend_from_slice(len_bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rlp_vectors() {
        let mut o = Vec::new();
        uint(&mut o, 0);
        assert_eq!(o, [0x80]);
        let mut o = Vec::new();
        uint(&mut o, 0x7f);
        assert_eq!(o, [0x7f]);
        let mut o = Vec::new();
        uint(&mut o, 0x80);
        assert_eq!(o, [0x81, 0x80]);
        let mut o = Vec::new();
        bytes(&mut o, &[0xaa; 56]);
        assert_eq!(&o[..2], &[0xb8, 56]);
        assert_eq!(o.len(), 58);
        let mut o = Vec::new();
        bytes(&mut o, &[0x00]);
        assert_eq!(o, [0x00], "a single byte below 0x80 is itself");
        let mut o = Vec::new();
        list(&mut o, &[]);
        assert_eq!(o, [0xc0]);
        let mut o = Vec::new();
        list(&mut o, &[0x01; 55]);
        assert_eq!(o[0], 0xf7, "a 55-byte payload is still a short list");
        let mut o = Vec::new();
        list(&mut o, &[0x01; 1024]);
        assert_eq!(
            &o[..3],
            &[0xf9, 0x04, 0x00],
            "a long list carries its length"
        );
        assert_eq!(o.len(), 1027);
    }
}
