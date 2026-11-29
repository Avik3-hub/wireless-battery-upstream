//! PC receiver port of Wireless Battery's C# RazerDevices driver (OpenRazer #2838).
use crate::device::{DeviceKind, DeviceStatus, PollContext};
use crate::hid::HidDev;
use crate::util::sleep_ms;

const VID: u16 = 0x1532;
const PID: u16 = 0x0577;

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

pub fn poll(ctx: &mut PollContext) {
    let channels = ctx.colls.iter().filter(|c| c.vid == VID && c.pid == PID);
    let control = channels.clone().find(|c| c.page() == 0xFF14 && c.usage() == 1 && c.in_len() >= 64 && c.out_len() >= 64);
    let wake = channels.clone().find(|c| c.page() == 0x000B && c.usage() == 5 && c.out_len() >= 2);
    let (Some(control), Some(wake)) = (control.and_then(HidDev::open), wake.and_then(HidDev::open)) else { return };
    ctx.claim(VID, PID);
    control.flush();
    if !control.write(&frame(0, 0x02)) { return }
    sleep_ms(50);
    if !control.write(&frame(0, 0x2A)) { return }
    sleep_ms(50);
    for _ in 0..3 {
        let _ = wake.write(&[0x05, 0]);
        sleep_ms(5);
    }
    let charging = ask(&control, 0x2A) == Some(1);
    let Some(percent @ 0..=100) = ask(&control, 0x21) else { return };
    ctx.add(DeviceStatus {
        key: "razer:blackshark-v3-pro".into(),
        name: "Razer BlackShark V3 Pro".into(),
        kind: DeviceKind::Headset,
        percent: i32::from(percent),
        charging,
        hw: Some((VID, PID)),
        ..Default::default()
    }, VID, PID);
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
