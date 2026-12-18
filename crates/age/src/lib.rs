//! The age v1 file format (<https://age-encryption.org/v1>) with X25519 recipients, streaming from a reader to a writer,
//! so that a dump of any size never sits in memory. Files open with `age -d -i` and `age -r` files open here.
//!
//! Decryption writes each 64 KiB chunk once it is authenticated: the output is complete and unchanged only when
//! [`decrypt`] returns `Ok`.
use aws_lc_rs::{
    aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305, NONCE_LEN},
    agreement::{self, PrivateKey, UnparsedPublicKey, X25519},
    encoding::{AsBigEndian, Curve25519SeedBin},
    hkdf, hmac, rand,
};
use data_encoding::BASE64_NOPAD;
use std::{
    fmt,
    io::{self, BufRead, BufReader, Read, Write},
    str::FromStr,
};
pub use zeroize::Zeroizing;
/// SHA-256 for the deployer, which checks a downloaded backup file against the one it uploaded, without another crate.
pub use aws_lc_rs::digest;

mod bech32;

const INTRO: &[u8] = b"age-encryption.org/v1\n";
const CHUNK: usize = 64 * 1024;
const TAG: usize = 16;
const FILE_KEY: usize = 16;
/// Lines longer than this are refused, so that a damaged file cannot fill the memory.
const MAX_LINE: u64 = 4096;
const MAX_HEADER: usize = 64 * 1024;

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// Not an age file, not for this identity, damaged or changed. Never holds a secret.
    Invalid(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => e.fmt(f),
            Error::Invalid(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

fn crypto<T, E>(result: Result<T, E>) -> Result<T, Error> {
    result.map_err(|_| Error::Invalid("the cryptography library failed"))
}

/// An X25519 identity, `AGE-SECRET-KEY-1...`. Debug never shows it.
pub struct Identity(PrivateKey);

impl Identity {
    pub fn generate() -> Result<Identity, Error> {
        crypto(PrivateKey::generate(&X25519)).map(Identity)
    }

    /// The identity in its text form. Handle it as the secret it is.
    pub fn to_secret(&self) -> Zeroizing<String> {
        let seed: Curve25519SeedBin = self.0.as_be_bytes().expect("an X25519 key always has a seed");
        let mut text = bech32::encode("age-secret-key-", seed.as_ref());
        text.make_ascii_uppercase();
        text
    }

    /// An identity file as `age-keygen` writes it, which `age -d -i` reads.
    pub fn to_file(&self) -> Zeroizing<String> {
        Zeroizing::new(format!("# public key: {}\n{}\n", self.recipient(), *self.to_secret()))
    }

    pub fn recipient(&self) -> Recipient {
        let public = self.0.compute_public_key().expect("an X25519 key always has a public key");
        Recipient(public.as_ref().try_into().expect("an X25519 public key has 32 bytes"))
    }

    /// The file key of an X25519 stanza, or None if it is for another identity.
    fn open_stanza(&self, share: &[u8; 32], body: &[u8]) -> Result<Option<Zeroizing<[u8; FILE_KEY]>>, Error> {
        let ours = self.recipient();
        let key = agreement::agree(&self.0, UnparsedPublicKey::new(&X25519, share), Error::Invalid("an X25519 stanza is invalid"), |shared| {
            wrap_key(shared, share, &ours.0)
        })?;
        let mut body = Zeroizing::new(body.to_vec());
        let Ok(plain) = key.open_in_place(Nonce::assume_unique_for_key([0; NONCE_LEN]), Aad::empty(), &mut body) else { return Ok(None) };
        let mut file_key = Zeroizing::new([0; FILE_KEY]);
        file_key.copy_from_slice(plain);
        Ok(Some(file_key))
    }
}

impl fmt::Debug for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Identity(redacted)")
    }
}

impl FromStr for Identity {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        let invalid = Error::Invalid("not an age X25519 identity (AGE-SECRET-KEY-1...)");
        match bech32::decode(text.trim()) {
            Some((hrp, seed)) if hrp == "age-secret-key-" && seed.len() == 32 => crypto(PrivateKey::from_private_key(&X25519, &seed)).map(Identity),
            _ => Err(invalid),
        }
    }
}

/// An X25519 recipient, `age1...`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Recipient([u8; 32]);

impl fmt::Display for Recipient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&bech32::encode("age", &self.0))
    }
}

impl FromStr for Recipient {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        match bech32::decode(text.trim()) {
            Some((hrp, key)) if hrp == "age" && key.len() == 32 => Ok(Recipient(key[..].try_into().expect("checked"))),
            _ => Err(Error::Invalid("not an age X25519 recipient (age1...)")),
        }
    }
}

fn hkdf(ikm: &[u8], salt: &[u8], info: &[u8]) -> Result<Zeroizing<[u8; 32]>, Error> {
    let mut out = Zeroizing::new([0; 32]);
    let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(ikm);
    crypto(crypto(prk.expand(&[info], hkdf::HKDF_SHA256))?.fill(&mut out[..]))?;
    Ok(out)
}

fn aead(key: &[u8; 32]) -> Result<LessSafeKey, Error> {
    Ok(LessSafeKey::new(crypto(UnboundKey::new(&CHACHA20_POLY1305, key))?))
}

fn wrap_key(shared: &[u8], share: &[u8; 32], recipient: &[u8; 32]) -> Result<LessSafeKey, Error> {
    // A low order point gives zero; the spec says to refuse it. Not secret dependent in a way that matters here.
    if shared.iter().all(|&b| b == 0) {
        return Err(Error::Invalid("an X25519 stanza is invalid"));
    }
    aead(&*hkdf(shared, &[&share[..], &recipient[..]].concat(), b"age-encryption.org/v1/X25519")?)
}

fn header_key(file_key: &[u8; FILE_KEY]) -> Result<hmac::Key, Error> {
    Ok(hmac::Key::new(hmac::HMAC_SHA256, &*hkdf(file_key, b"", b"header")?))
}

fn payload_key(file_key: &[u8; FILE_KEY], nonce: &[u8; 16]) -> Result<LessSafeKey, Error> {
    aead(&*hkdf(file_key, nonce, b"payload")?)
}

/// STREAM: an 11 byte big-endian counter, then 1 for the last chunk.
fn chunk_nonce(counter: u64, last: bool) -> Nonce {
    let mut nonce = [0; NONCE_LEN];
    nonce[3..11].copy_from_slice(&counter.to_be_bytes());
    nonce[11] = last.into();
    Nonce::assume_unique_for_key(nonce)
}

/// Fills `buf` unless the input ends first; returns how much it read.
fn fill(input: &mut impl Read, buf: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match input.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(read) => n += read,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

/// Encrypts everything `input` gives to one recipient. Flushes `output` at the end.
pub fn encrypt(to: &Recipient, mut input: impl Read, mut output: impl Write) -> Result<(), Error> {
    let mut file_key = Zeroizing::new([0; FILE_KEY]);
    crypto(rand::fill(&mut file_key[..]))?;
    let ephemeral = crypto(PrivateKey::generate(&X25519))?;
    let share: [u8; 32] = crypto(ephemeral.compute_public_key())?.as_ref().try_into().expect("32 bytes");
    let key = agreement::agree(&ephemeral, UnparsedPublicKey::new(&X25519, &to.0), Error::Invalid("the recipient is invalid"), |shared| {
        wrap_key(shared, &share, &to.0)
    })?;
    let mut body = [0; FILE_KEY + TAG];
    body[..FILE_KEY].copy_from_slice(&file_key[..]);
    let tag = crypto(key.seal_in_place_separate_tag(Nonce::assume_unique_for_key([0; NONCE_LEN]), Aad::empty(), &mut body[..FILE_KEY]))?;
    body[FILE_KEY..].copy_from_slice(tag.as_ref());
    // 32 bytes are 43 characters: one body line, shorter than 64, so it ends the stanza.
    let mut header = format!("age-encryption.org/v1\n-> X25519 {}\n{}\n---", BASE64_NOPAD.encode(&share), BASE64_NOPAD.encode(&body));
    let mac = hmac::sign(&header_key(&file_key)?, header.as_bytes());
    header.push_str(&format!(" {}\n", BASE64_NOPAD.encode(mac.as_ref())));
    output.write_all(header.as_bytes())?;

    let mut nonce = [0; 16];
    crypto(rand::fill(&mut nonce))?;
    output.write_all(&nonce)?;
    let key = payload_key(&file_key, &nonce)?;
    let mut buf = vec![0; CHUNK];
    let mut n = fill(&mut input, &mut buf)?;
    for counter in 0.. {
        // A full chunk is the last one only if nothing follows: look one byte ahead.
        let mut next = [0];
        let more = n == CHUNK && fill(&mut input, &mut next)? == 1;
        let tag = crypto(key.seal_in_place_separate_tag(chunk_nonce(counter, !more), Aad::empty(), &mut buf[..n]))?;
        output.write_all(&buf[..n])?;
        output.write_all(tag.as_ref())?;
        if !more {
            break;
        }
        buf[0] = next[0];
        n = 1 + fill(&mut input, &mut buf[1..])?;
    }
    output.flush()?;
    Ok(())
}

/// Reads one line, with its newline, and adds it to the header.
fn line<'h>(input: &mut impl BufRead, header: &'h mut Vec<u8>) -> Result<&'h [u8], Error> {
    let start = header.len();
    input.take(MAX_LINE).read_until(b'\n', header)?;
    if header.last() != Some(&b'\n') || header.len() > MAX_HEADER {
        return Err(Error::Invalid("the age header is damaged"));
    }
    Ok(&header[start..header.len() - 1])
}

fn base64(text: &[u8]) -> Result<Vec<u8>, Error> {
    BASE64_NOPAD.decode(text).map_err(|_| Error::Invalid("the age header is damaged"))
}

/// Decrypts an age file for this identity. Flushes `output` at the end.
pub fn decrypt(identity: &Identity, input: impl Read, mut output: impl Write) -> Result<(), Error> {
    let damaged = Error::Invalid("the age header is damaged");
    let mut input = BufReader::with_capacity(CHUNK + TAG, input);
    let mut header = Vec::new();
    if line(&mut input, &mut header)? != &INTRO[..INTRO.len() - 1] {
        return Err(Error::Invalid("not an age v1 file"));
    }
    let mut file_key = None;
    let mac = loop {
        let start = header.len();
        let text = line(&mut input, &mut header)?;
        if let Some(mac) = text.strip_prefix(b"--- ") {
            let mac = base64(mac)?;
            // The MAC covers the header up to and including "---".
            header.truncate(start + 3);
            break mac;
        }
        let args: Vec<&[u8]> = text.strip_prefix(b"-> ").ok_or(Error::Invalid("the age header is damaged"))?.split(|&b| b == b' ').collect();
        if args.iter().any(|a| a.is_empty() || !a.iter().all(|b| (33..=126).contains(b))) {
            return Err(damaged);
        }
        let x25519 = args[0] == b"X25519";
        let share = match &args[..] {
            [_, share] if x25519 => Some(<[u8; 32]>::try_from(base64(share)?).map_err(|_| Error::Invalid("an X25519 stanza is invalid"))?),
            _ if x25519 => return Err(Error::Invalid("an X25519 stanza is invalid")),
            _ => None,
        };
        // The body: full lines of 64 characters, then a shorter one, maybe empty.
        let mut body = Vec::new();
        loop {
            let text = line(&mut input, &mut header)?;
            if text.len() > 64 {
                return Err(damaged);
            }
            body.extend(base64(text)?);
            if text.len() < 64 {
                break;
            }
        }
        if let (Some(share), None) = (share, &file_key) {
            if body.len() != FILE_KEY + TAG {
                return Err(Error::Invalid("an X25519 stanza is invalid"));
            }
            file_key = identity.open_stanza(&share, &body)?;
        }
    };
    let file_key = file_key.ok_or(Error::Invalid("this file is not encrypted to this key"))?;
    hmac::verify(&header_key(&file_key)?, &header, &mac).map_err(|_| Error::Invalid("the age header was changed"))?;

    let mut nonce = [0; 16];
    if fill(&mut input, &mut nonce)? < nonce.len() {
        return Err(Error::Invalid("the age file is cut short"));
    }
    let key = payload_key(&file_key, &nonce)?;
    let mut buf = vec![0; CHUNK + TAG];
    let mut n = fill(&mut input, &mut buf)?;
    for counter in 0.. {
        let mut next = [0];
        let more = n == buf.len() && fill(&mut input, &mut next)? == 1;
        let cut = Error::Invalid("the age file is damaged, changed or cut short");
        if n < TAG {
            return Err(cut);
        }
        let plain = key.open_in_place(chunk_nonce(counter, !more), Aad::empty(), &mut buf[..n]).map_err(|_| cut)?;
        // Only an empty file has an empty chunk.
        if plain.is_empty() && counter > 0 {
            return Err(Error::Invalid("the age file ends with an empty chunk"));
        }
        output.write_all(plain)?;
        if !more {
            break;
        }
        buf[0] = next[0];
        n = 1 + fill(&mut input, &mut buf[1..])?;
    }
    output.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Made by age v1.4.0 (`age-keygen -pq=false`, `age -r`): a test key, nothing else uses it.
    const KEY: &str = "AGE-SECRET-KEY-1VVUPXVTHCM7R9DN80K258V6D8NVH8HLHYJAYLNGT07KYHUYT42LQE7QNQ5";
    const PUBLIC: &str = "age1hy4ts0ul7qn42yyu4sd4df3kl6hw5wapy7gjdus8pp4uxz3av3jq6f7c6f";
    const PLAIN: &str = "YWdlLWVuY3J5cHRpb24ub3JnL3YxCi0+IFgyNTUxOSBzL1kxMENRVkcvLzJoT3JmZFh4d3RnQ01YWmVGOW4vdGxZU3ZaSG9JQjJrCkNHSEN4d0xqSnBtQVErZXNKMTZQeHEzRFRvOVVBNytTU0I4SEdoQ093Z2sKLS0tIExZaXpJU3lHSktrbUdHMElkQW80OXBKcEEzSU5sNFQ2RWNRc1Yrb2MzdlEK2eyX159CfhM63vx3baqZVbiArQRjP/aT9S+Tw3bdXaaq30fszfZ7hOoKwhiienUB8JcpLYsWw8g=";
    const EMPTY: &str = "YWdlLWVuY3J5cHRpb24ub3JnL3YxCi0+IFgyNTUxOSBXdDdVY2xaOGd3OTgxZU1YT2pzMlBBVVpKTzNEclh0WE53TnJKYXg1c25JCjFVVng1OVdWRTQvNkhZdFBCSEpjbURXOXUrOUVvQStvOHAxak4wUDVBR3cKLS0tIC9WTzRPMlB4dnpSbm1BZDdYMmRQbXczbVNoSllHZ2tZNGtzbm5HZWl1UEkKp1i4dk+HemZ4Xgkn1no74zpNGrZmaBbw6lNO6m5gN1o=";

    fn open(identity: &Identity, file: &[u8]) -> Result<Vec<u8>, Error> {
        let mut out = Vec::new();
        decrypt(identity, file, &mut out).map(|()| out)
    }

    fn file(b64: &str) -> Vec<u8> {
        data_encoding::BASE64.decode(b64.as_bytes()).unwrap()
    }

    #[test]
    fn reads_keys_and_files_of_the_age_cli() {
        let identity: Identity = KEY.parse().unwrap();
        assert_eq!(identity.recipient().to_string(), PUBLIC);
        assert_eq!(PUBLIC.parse::<Recipient>().unwrap(), identity.recipient());
        assert_eq!(*identity.to_secret(), KEY);
        assert_eq!(*identity.to_file(), format!("# public key: {PUBLIC}\n{KEY}\n"));
        assert_eq!(open(&identity, &file(PLAIN)).unwrap(), b"temuku age known answer\n");
        assert_eq!(open(&identity, &file(EMPTY)).unwrap(), b"");
        assert_eq!(format!("{identity:?}"), "Identity(redacted)");
    }

    #[test]
    fn round_trips_at_every_chunk_edge() {
        let identity = Identity::generate().unwrap();
        for size in [0, 1, CHUNK - 1, CHUNK, CHUNK + 1, 2 * CHUNK, 3 * CHUNK + 17] {
            let plain: Vec<u8> = (0..size).map(|i| (i * 31 % 251) as u8).collect();
            let mut sealed = Vec::new();
            encrypt(&identity.recipient(), &plain[..], &mut sealed).unwrap();
            let chunks = size.div_ceil(CHUNK).max(1);
            let header = sealed.len() - 16 - size - chunks * TAG;
            assert!(header < 250, "{size}: {header}");
            assert_eq!(open(&identity, &sealed).unwrap(), plain, "{size}");
        }
    }

    #[test]
    fn refuses_other_keys_and_changed_files() {
        let identity: Identity = KEY.parse().unwrap();
        let good = file(PLAIN);
        let other = Identity::generate().unwrap();
        assert!(matches!(open(&other, &good), Err(Error::Invalid("this file is not encrypted to this key"))));
        // Any flipped bit: in the header, the MAC, the nonce or the payload.
        for i in (0..good.len()).step_by(7) {
            let mut bad = good.clone();
            bad[i] ^= 1;
            assert!(open(&identity, &bad).is_err(), "byte {i}");
        }
        for cut in [10, good.len() - 60, good.len() - 1] {
            assert!(open(&identity, &good[..cut]).is_err(), "cut at {cut}");
        }
        let mut longer = good.clone();
        longer.push(0);
        assert!(open(&identity, &longer).is_err());

        // A file of two chunks without its last one, and one with an empty chunk after a full one.
        let plain = vec![7; 2 * CHUNK];
        let mut sealed = Vec::new();
        encrypt(&identity.recipient(), &plain[..], &mut sealed).unwrap();
        assert!(open(&identity, &sealed[..sealed.len() - CHUNK - TAG]).is_err());
        let header = sealed.len() - 2 * (CHUNK + TAG);
        let key = {
            // Rebuild the payload key to append a valid empty last chunk: the reader must still refuse it.
            let text = std::str::from_utf8(&sealed[..header - 16]).unwrap();
            let share: [u8; 32] = base64(&text.lines().nth(1).unwrap().as_bytes()[10..]).unwrap().try_into().unwrap();
            let body = base64(text.lines().nth(2).unwrap().as_bytes()).unwrap();
            let file_key = identity.open_stanza(&share, &body).unwrap().unwrap();
            payload_key(&file_key, sealed[header - 16..header].try_into().unwrap()).unwrap()
        };
        let mut forged = sealed[..header + CHUNK + TAG].to_vec();
        let mut again = vec![7; CHUNK];
        let tag = key.seal_in_place_separate_tag(chunk_nonce(1, false), Aad::empty(), &mut again).unwrap();
        forged.extend(&again);
        forged.extend(tag.as_ref());
        let tag = key.seal_in_place_separate_tag(chunk_nonce(2, true), Aad::empty(), &mut []).unwrap();
        forged.extend(tag.as_ref());
        assert!(matches!(open(&identity, &forged), Err(Error::Invalid("the age file ends with an empty chunk"))));
    }

    #[test]
    fn refuses_bad_keys() {
        for text in ["", "age1hy4ts0ul7qn42yyu4sd4df3kl6hw5wapy7gjdus8pp4uxz3av3jq6f7c6f", "AGE-SECRET-KEY-1VVUPXVTHCM7R9DN80K258V6D8NVH8HLHYJAYLNGT07KYHUYT42LQE7QNQ6"] {
            assert!(text.parse::<Identity>().is_err(), "{text}");
        }
        assert!(KEY.parse::<Recipient>().is_err());
        // A low order point as the recipient: the shared secret is zero.
        let zero = Recipient([0; 32]);
        assert!(encrypt(&zero, &b"x"[..], Vec::new()).is_err());
    }
}
