//! PC receiver / cable port of Wireless Battery's C# RazerDevices driver (OpenRazer #2838 / #2794).
//!
//! - 2.4 GHz dongle: `1532:0577`
//! - USB cable: `1532:0576` (same FF14 control + RF-wake collections; charging while on the cable)
use crate::device::{DeviceKind, DeviceStatus, PollContext};
use crate::hid::HidDev;
use crate::util::sleep_ms;

const VID: u16 = 0x1532;
const DONGLE: u16 = 0x0577;
const CABLE: u16 = 0x0576;

fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |accumulator, byte| accumulator ^ byte)
}

fn frame(route: u8, command: u8) -> [u8; 64] {
    let mut bytes = [0; 64];
    bytes[0] = 2;
    bytes[2] = 0x60;
    bytes[6] = 4;
    bytes[9] = route;
    bytes[10] = command;
    bytes[62] = checksum(&bytes[..62]);
    bytes
}

fn parse(reply: &[u8], command: u8) -> Option<u8> {
    (reply.len() >= 63 && reply[0] == 2 && reply[10] == command
        && reply[12] == 1 && checksum(&reply[..62]) == reply[62]).then(|| reply[13])
}

fn ask(control: &HidDev, command: u8) -> Option<u8> {
    control.flush();
    control.ask(&frame(0x80, command), 700, |reply| parse(reply, command))
}

fn read_product(ctx: &mut PollContext, pid: u16) -> Option<DeviceStatus> {
    let channels = ctx.colls.iter().filter(|c| c.vid == VID && c.pid == pid);
    let control = channels.clone().find(|c| c.page() == 0xFF14 && c.usage() == 1 && c.in_len() >= 64 && c.out_len() >= 64);
    let wake = channels.clone().find(|c| c.page() == 0x000B && c.usage() == 5 && c.out_len() >= 2);
    let (Some(control), Some(wake)) = (control.and_then(HidDev::open), wake.and_then(HidDev::open)) else { return None };
    control.flush();
    if !control.write(&frame(0, 0x02)) { return None }
    sleep_ms(50);
    if !control.write(&frame(0, 0x2A)) { return None }
    sleep_ms(50);
    for _ in 0..3 {
        let _ = wake.write(&[0x05, 0]);
        sleep_ms(5);
    }
    let charging_bit = ask(&control, 0x2A) == Some(1);
    let Some(percent @ 0..=100) = ask(&control, 0x21) else { return None };
    // On the USB cable the headset is powered from the host; the charging report is not always sent.
    let charging = charging_bit || pid == CABLE;
    Some(DeviceStatus {
        key: "razer:blackshark-v3-pro".into(),
        name: "Razer BlackShark V3 Pro".into(),
        kind: DeviceKind::Headset,
        via: if pid == CABLE { "USB cable" } else { "2.4 GHz receiver" }.into(),
        percent: i32::from(percent),
        charging,
        hw: Some((VID, pid)),
        grace_sec: 180,
        ..Default::default()
    })
}

pub fn poll(ctx: &mut PollContext) {
    // Prefer the cable when both are present — the dongle goes quiet while charging over USB.
    let on_cable = ctx.colls.iter().any(|c| c.vid == VID && c.pid == CABLE);
    let order = if on_cable { [CABLE, DONGLE] } else { [DONGLE, CABLE] };
    for pid in order {
        if ctx.is_claimed(VID, pid) { continue }
        if let Some(status) = read_product(ctx, pid) {
            ctx.add(status, VID, pid);
            if on_cable {
                ctx.claim(VID, DONGLE);
            }
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_the_pc_receiver_status_packet() {
        let mut reply = frame(0x80, 0x21);
        assert_eq!(parse(&reply, 0x21), None);
        reply[12] = 1;
        reply[13] = 84;
        reply[62] = checksum(&reply[..62]);
        assert_eq!(parse(&reply, 0x21), Some(84));
        assert_eq!(parse(&reply, 0x2A), None);
        reply[62] ^= 1;
        assert_eq!(parse(&reply, 0x21), None);
    }
}
