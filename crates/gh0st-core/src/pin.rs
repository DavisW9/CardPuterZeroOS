//! A separate six-digit screen credential. It never unlocks the keyring or
//! replaces the Linux password. The on-disk verifier is salted Argon2id.

use ctutils::CtEq;
use std::io::Read;
use zeroize::Zeroizing;

pub fn valid(pin: &[u8]) -> bool {
    pin.len() == 6 && pin.iter().all(u8::is_ascii_digit)
}

fn derive(pin: &[u8], salt: &[u8; 16]) -> Option<Zeroizing<[u8; 32]>> {
    let params = argon2::Params::new(32 * 1024, 2, 1, Some(32)).ok()?;
    let a = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    let mut out = Zeroizing::new([0; 32]);
    a.hash_password_into(pin, salt, &mut *out).ok()?;
    Some(out)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn decode<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 || !s.is_ascii() {
        return None;
    }
    let mut out = [0; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// Generate a verifier, never persist the PIN itself.
pub fn make(pin: &[u8]) -> Option<String> {
    if !valid(pin) {
        return None;
    }
    let mut salt = [0; 16];
    std::fs::File::open("/dev/urandom")
        .ok()?
        .read_exact(&mut salt)
        .ok()?;
    let hash = derive(pin, &salt)?;
    Some(format!("v1${}${}", hex(&salt), hex(&*hash)))
}

/// Missing or malformed records never count as a match.
pub fn verify(record: &str, pin: &[u8]) -> bool {
    if !valid(pin) {
        return false;
    }
    let mut parts = record.split('$');
    let Some("v1") = parts.next() else {
        return false;
    };
    let Some(salt) = parts.next().and_then(decode::<16>) else {
        return false;
    };
    let Some(hash) = parts.next().and_then(decode::<32>) else {
        return false;
    };
    if parts.next().is_some() {
        return false;
    }
    derive(pin, &salt).is_some_and(|actual| bool::from(actual.ct_eq(&hash)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_ascii_digits_only() {
        assert!(valid(b"001234"));
        for bad in [
            b"12345".as_slice(),
            b"1234567",
            b"01234a",
            "１２３４５６".as_bytes(),
        ] {
            assert!(!valid(bad));
            assert!(make(bad).is_none());
        }
    }

    #[test]
    fn salted_records_match_only_the_correct_pin() {
        let a = make(b"001234").unwrap();
        let b = make(b"001234").unwrap();
        assert_ne!(a, b);
        assert!(verify(&a, b"001234"));
        assert!(!verify(&a, b"001235"));
        assert!(!verify("v1$corrupt", b"001234"));
        assert!(!verify(&(a + "$extra"), b"001234"));
    }
}
