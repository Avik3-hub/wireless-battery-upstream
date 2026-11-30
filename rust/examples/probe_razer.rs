fn main() {
    for c in wireless_battery::hid::enum_hid() {
        if c.vid == 0x1532 && (c.pid == 0x0576 || c.pid == 0x0577) {
            println!("{:04X}:{:04X} page={:04X} usage={:04X} iface={} in={} out={} feat={}",
                c.vid, c.pid, c.page(), c.usage(), c.iface, c.in_len(), c.out_len(), c.feat_len());
        }
    }
}
