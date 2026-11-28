//! Wi-Fi (IEEE 802.11) support scaffold.
//!
//! Real Wi-Fi requires per-chipset firmware and 802.11 MAC/PHY which is far
//! beyond a 100 MB teaching kernel, and no emulated Wi-Fi NIC exists in QEMU.
//! This module:
//!   * detects a Wi-Fi PCI controller (class 0x02 / subclass 0x80),
//!   * exposes the 802.11 frame model and an interface abstraction,
//!   * registers honestly as "present but no driver" when hardware exists.
//!
//! On real Wi-Fi hardware a chipset driver would implement `WifiOps`.

#![allow(dead_code)]

use crate::pci;

pub const CLASS_NETWORK: u8 = 0x02;
pub const SUBCLASS_WIRELESS: u8 = 0x80; // wireless controller (incl. Wi-Fi)

// IEEE 802.11 frame control types
pub const FC_TYPE_MGMT: u16 = 0b00;
pub const FC_TYPE_CTRL: u16 = 0b01;
pub const FC_TYPE_DATA: u16 = 0b10;
// management subtypes
pub const MGMT_BEACON: u16 = 8;
pub const MGMT_PROBE_REQ: u16 = 4;
pub const MGMT_PROBE_RESP: u16 = 5;
pub const MGMT_AUTH: u16 = 11;
pub const MGMT_ASSOC_REQ: u16 = 0;
pub const MGMT_ASSOC_RESP: u16 = 1;

#[derive(Clone, Copy, PartialEq)]
pub enum WifiState {
    NoHardware,
    HardwarePresentNoDriver,
    Down,
    Scanning,
    Associated,
}

pub struct WifiInfo {
    pub state: WifiState,
    pub vendor_id: u16,
    pub device_id: u16,
    pub bssid: [u8; 6],
    pub ssid: [u8; 32],
    pub ssid_len: usize,
    pub channel: u8,
    pub rssi_dbm: i8,
}

impl WifiInfo {
    pub const fn empty() -> Self {
        WifiInfo { state: WifiState::NoHardware, vendor_id: 0, device_id: 0, bssid: [0; 6], ssid: [0; 32], ssid_len: 0, channel: 0, rssi_dbm: 0 }
    }
}

/// Detect a Wi-Fi PCI controller. Returns info; `state` reflects whether a
/// driver actually bound (none shipped) vs. hardware presence.
pub fn probe() -> WifiInfo {
    let mut info = WifiInfo::empty();
    pci::enumerate(|d| {
        if d.class_code == CLASS_NETWORK && d.subclass == SUBCLASS_WIRELESS {
            info.vendor_id = d.vendor_id;
            info.device_id = d.device_id;
            info.state = WifiState::HardwarePresentNoDriver;
        }
    });
    info
}

/// A chipset driver would implement this trait.
pub trait WifiOps {
    fn scan(&mut self);
    fn associate(&mut self, ssid: &[u8], passphrase: &[u8]) -> bool;
    fn disassociate(&mut self);
    fn send_80211(&mut self, frame: &[u8]) -> bool;
    fn poll_80211(&mut self, out: &mut [u8]) -> Option<usize>;
}
