//! Asks a STUN server how we look from outside. Only the few bytes of it that are needed.

use std::net::SocketAddr;

/// Which question an answer belongs to.
pub(super) type Question = [u8; 12];

const MAGIC: u32 = 0x2112_A442;
/// The attribute with our address, mixed with [`MAGIC`].
const XOR_MAPPED_ADDRESS: u16 = 0x20;

/// The packet that asks.
pub(super) fn ask(question: Question) -> [u8; 20] {
    let mut packet = [0; 20];
    packet[1] = 1;
    packet[4..8].copy_from_slice(&MAGIC.to_be_bytes());
    packet[8..].copy_from_slice(&question);
    packet
}

/// To which question this packet is an answer, if it is one.
pub(super) fn question(packet: &[u8]) -> Option<Question> {
    let is_answer = packet.starts_with(&[1, 1]) && packet.get(4..8)? == MAGIC.to_be_bytes();
    is_answer
        .then(|| packet.get(8..20)?.try_into().ok())
        .flatten()
}

/// The address in an answer.
pub(super) fn address(packet: &[u8]) -> Option<SocketAddr> {
    let mask: [u8; 16] = packet.get(4..20)?.try_into().ok()?;
    let mut rest = packet.get(20..)?;
    loop {
        let (kind, after) = rest.split_first_chunk()?;
        let (length, after) = after.split_first_chunk()?;
        let length = usize::from(u16::from_be_bytes(*length));
        let value = after.get(..length)?;
        if u16::from_be_bytes(*kind) != XOR_MAPPED_ADDRESS {
            rest = after.get(length.next_multiple_of(4)..)?;
            continue;
        }
        let port = u16::from_be_bytes([value.get(2)? ^ mask[0], value.get(3)? ^ mask[1]]);
        let ip = value.get(4..)?.iter().zip(mask).map(|(it, mask)| it ^ mask);
        let ip: Vec<u8> = ip.collect();
        if value.len() > 20 {
            return None;
        }
        return match <[u8; 4]>::try_from(&ip[..]) {
            Ok(ip) => Some((ip, port).into()),
            Err(_) => Some((<[u8; 16]>::try_from(ip).ok()?, port).into()),
        };
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    /// From RFC 5769, without what we do not read.
    #[test]
    fn the_example_of_the_standard_is_read() {
        let id = *b"\xb7\xe7\xa7\x01\xbc\x34\xd6\x86\xfa\x87\xdf\xae";
        let mut packet = b"\x01\x01\x00\x18\x21\x12\xa4\x42".to_vec();
        packet.extend(id);
        packet.extend(b"\x80\x22\x00\x0b\x74\x65\x73\x74\x20\x76\x65\x63\x74\x6f\x72\x20");
        packet.extend(b"\x00\x20\x00\x08\x00\x01\xa1\x47\xe1\x12\xa6\x43");
        assert_eq!(question(&packet), Some(id));
        assert_eq!(address(&packet), Some("192.0.2.1:32853".parse().unwrap()));
        assert_eq!(question(&ask(id)), None, "a question is no answer");
    }

    proptest! {
        #[test]
        fn no_packet_breaks_it(rest: Vec<u8>) {
            let packet = [&[1, 1, 0, 0, 0x21, 0x12, 0xa4, 0x42][..], &rest].concat();
            let _ = (question(&packet), address(&packet), address(&rest));
        }
    }
}
