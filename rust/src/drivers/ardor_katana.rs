//! Experimental ARDOR GAMING Katana probe on the 05AC:024F 2.4 GHz receiver.
//! The 8-byte FFB5 channel matches the descriptor of another OEM receiver
//! whose read-only status command is B5 01. The Katana receiver replied
//! B5 01 01 38 00 00 00 00 in a live probe; byte 3 is treated as an
//! experimental battery percentage.

use crate::device::{DeviceKind, DeviceStatus, PollContext};
use crate::hid::{self, HidColl, HidDev};

const VID: u16 = 0x05AC;
const PID: u16 = 0x024F;
const REQUEST: [u8; 8] = [0xB5, 0x01, 0, 0, 0, 0, 0, 0];

fn is_katana_channel(c: &HidColl) -> bool {
    c.vid == VID && c.pid == PID && c.page() == 0xFFB5 && c.usage() == 1
        && c.in_len() == 8 && c.out_len() == 8 && c.feat_len() == 0
        && hid::product_string(c) == "USB Dongle"
}

fn query(c: &HidColl) -> Option<Vec<u8>> {
    let d = HidDev::open(c)?;
    d.flush();
    if !d.write_timeout(&REQUEST, 300) {
        return None;
    }
    d.read(400)
}

fn parse(frame: &[u8]) -> Option<i32> {
    if frame.len() != 8 || frame[0] != 0xB5 || frame[1] != 0x01 || frame[2] != 1 {
        return None;
    }
    let percent = frame[3];
    (1..=100).contains(&percent).then_some(percent as i32)
}

pub fn poll(ctx: &mut PollContext) {
    if ctx.is_claimed(VID, PID) {
        return;
    }
    let Some(c) = ctx.colls.iter().find(|c| is_katana_channel(c)).cloned() else { return };
    let Some(frame) = query(&c) else { return };
    let Some(percent) = parse(&frame) else { return };
    ctx.add(DeviceStatus {
        key: "ardor:katana:2.4g".into(),
        name: "ARDOR GAMING Katana (experimental)".into(),
        kind: DeviceKind::Keyboard,
        percent,
        via: "2.4 GHz receiver".into(),
        hw: Some((VID, PID)),
        grace_sec: 1800,
        ..Default::default()
    }, VID, PID);
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn status_packet_requires_valid_percent() {
        assert_eq!(parse(&[0xB5, 0x01, 1, 67, 27, 0x02, 0x0E, 40]), Some(67));
        assert_eq!(parse(&[0xB5, 0x01, 1, 56, 0, 0, 0, 0]), Some(56));
        assert_eq!(parse(&[0xB5, 0x01, 1, 0, 27, 0x02, 0x0E, 40]), None);
    }
}
