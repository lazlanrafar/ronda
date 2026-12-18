//! Bech32 (BIP 173, not bech32m) as age uses it: no length limit. Secret bytes pass through, so every buffer is zeroized.
use zeroize::Zeroizing;

const CHARSET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";

fn polymod(values: impl Iterator<Item = u8>) -> u32 {
    const GEN: [u32; 5] = [0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3];
    values.fold(1, |chk, v| {
        let top = chk >> 25;
        let chk = ((chk & 0x1ffffff) << 5) ^ u32::from(v);
        (0..5).filter(|i| (top >> i) & 1 == 1).fold(chk, |chk, i| chk ^ GEN[i])
    })
}

fn expand(hrp: &str) -> impl Iterator<Item = u8> + '_ {
    hrp.bytes().map(|b| b >> 5).chain([0]).chain(hrp.bytes().map(|b| b & 31))
}

/// Regroups bits; `pad` for 8 to 5. From 5 to 8 the left over bits must be fewer than 5 and zero.
fn regroup(data: &[u8], from: u32, to: u32, pad: bool) -> Option<Zeroizing<Vec<u8>>> {
    let (mut acc, mut bits) = (0u32, 0u32);
    let mut out = Zeroizing::new(Vec::with_capacity(data.len() * from as usize / to as usize + 1));
    let max = (1 << to) - 1;
    for &v in data {
        acc = (acc << from) | u32::from(v);
        bits += from;
        while bits >= to {
            bits -= to;
            out.push(((acc >> bits) & max) as u8);
        }
    }
    if pad && bits > 0 {
        out.push(((acc << (to - bits)) & max) as u8);
    } else if !pad && (bits >= from || (acc << (to - bits)) & max != 0) {
        return None;
    }
    Some(out)
}

/// Lower case. `hrp` is lower case ASCII.
pub fn encode(hrp: &str, data: &[u8]) -> Zeroizing<String> {
    let data = regroup(data, 8, 5, true).expect("padding never fails");
    let check = polymod(expand(hrp).chain(data.iter().copied()).chain([0; 6])) ^ 1;
    let mut out = Zeroizing::new(String::with_capacity(hrp.len() + 1 + data.len() + 6));
    out.push_str(hrp);
    out.push('1');
    out.extend(data.iter().map(|&v| CHARSET[v as usize] as char));
    out.extend((0..6).map(|i| CHARSET[((check >> (5 * (5 - i))) & 31) as usize] as char));
    out
}

/// The human readable part in lower case, and the data. All upper or all lower case.
pub fn decode(text: &str) -> Option<(String, Zeroizing<Vec<u8>>)> {
    if !text.bytes().all(|b| (33..=126).contains(&b)) || (text.bytes().any(|b| b.is_ascii_lowercase()) && text.bytes().any(|b| b.is_ascii_uppercase())) {
        return None;
    }
    let (hrp, data) = text.rsplit_once('1')?;
    if hrp.is_empty() || data.len() < 6 {
        return None;
    }
    let hrp = hrp.to_ascii_lowercase();
    let mut values = Zeroizing::new(Vec::with_capacity(data.len()));
    for b in data.bytes() {
        values.push(CHARSET.iter().position(|&c| c == b.to_ascii_lowercase())? as u8);
    }
    if polymod(expand(&hrp).chain(values.iter().copied())) != 1 {
        return None;
    }
    Some((hrp, regroup(&values[..values.len() - 6], 5, 8, false)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bip173_vectors() {
        let (hrp, data) = decode("A12UEL5L").unwrap();
        assert_eq!((hrp.as_str(), data.len()), ("a", 0));
        let text = "abcdef1qpzry9x8gf2tvdw0s3jn54khce6mua7lmqqqxw";
        let (hrp, data) = decode(text).unwrap();
        assert_eq!(hrp, "abcdef");
        assert_eq!(data[..], [0x00, 0x44, 0x32, 0x14, 0xc7, 0x42, 0x54, 0xb6, 0x35, 0xcf, 0x84, 0x65, 0x3a, 0x56, 0xd7, 0xc6, 0x75, 0xbe, 0x77, 0xdf]);
        assert_eq!(*encode(&hrp, &data), text);
        assert_eq!(decode("?1ezyfcl").unwrap().0, "?");
    }

    #[test]
    fn refuses_what_is_not_bech32() {
        for text in ["A1G7SGD8", "abcdef1qpzry9x8gf2tvdw0s3jn54khce6mua7lmqqqxx", "aBcdef1qpzry9x8gf2tvdw0s3jn54khce6mua7lmqqqxw", "1qzzfhee", "a1b2c3", "an1 longer", "abc1qqqqqb"] {
            assert!(decode(text).is_none(), "{text}");
        }
    }
}
