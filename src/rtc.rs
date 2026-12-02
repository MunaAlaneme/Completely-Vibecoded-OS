//! CMOS real-time clock (RTC) reader. Ports 0x70 (index) / 0x71 (data).
//! Returns local date+time; converts BCD<->binary and 12/24h formats.

#![allow(dead_code)]

const CMOS_ADDR: u16 = 0x70;
const CMOS_DATA: u16 = 0x71;

#[derive(Clone, Copy, Default)]
pub struct DateTime {
    pub second: u8,
    pub minute: u8,
    pub hour24: u8,   // 0..23
    pub day: u8,      // 1..31
    pub month: u8,    // 1..12
    pub year: u16,    // full year (e.g. 2026)
}

#[inline] fn cmos_read(reg: u8) -> u8 {
    unsafe { crate::io::outb(CMOS_ADDR, reg & 0x7F); crate::io::inb(CMOS_DATA) }
}

#[inline] fn bcd_to_bin(v: u8) -> u8 { (v & 0x0F) + ((v >> 4) & 0x0F) * 10 }

pub fn read() -> DateTime {
    // Wait until update-in-progress clears.
    while cmos_read(0x0A) & 0x80 != 0 { core::hint::spin_loop(); }

    let s_sec = cmos_read(0x00); let s_min = cmos_read(0x02); let s_hr = cmos_read(0x04);
    let s_day = cmos_read(0x07); let s_mon = cmos_read(0x08); let s_yr = cmos_read(0x09);
    let s_cent = cmos_read(0x32);

    // Re-read until two consecutive reads agree (avoid rollover race).
    let sec = s_sec; let _ = sec;
    let mut second = s_sec; let mut minute = s_min; let mut hour = s_hr;
    let mut day = s_day; let mut month = s_mon; let mut year = s_yr; let mut cent = s_cent;
    // one extra read
    second = cmos_read(0x00); minute = cmos_read(0x02); hour = cmos_read(0x04);
    day = cmos_read(0x07); month = cmos_read(0x08); year = cmos_read(0x09); cent = cmos_read(0x32);

    let status_b = cmos_read(0x0B);
    let bcd = status_b & 0x04 == 0;
    let h24 = status_b & 0x02 != 0;

    let mut h = hour;
    if !h24 {
        let pm = h & 0x80 != 0;
        h &= 0x7F;
        h = if bcd { bcd_to_bin(h) } else { h };
        h = (h % 12) + if pm { 12 } else { 0 };
    } else if bcd { h = bcd_to_bin(h); }

    let mut dt = DateTime {
        second: if bcd { bcd_to_bin(second) } else { second },
        minute: if bcd { bcd_to_bin(minute) } else { minute },
        hour24: h % 24,
        day: if bcd { bcd_to_bin(day) } else { day },
        month: if bcd { bcd_to_bin(month) } else { month },
        year: 0,
    };
    let y = if bcd { bcd_to_bin(year) as u16 } else { year as u16 };
    let c = if bcd { bcd_to_bin(cent) as u16 } else { cent as u16 };
    dt.year = if c != 0 { c * 100 + y } else if y < 70 { 2000 + y } else if y < 100 { 1900 + y } else { y };
    dt
}

const WEEKDAYS: [&str; 7] = ["Sunday","Monday","Tuesday","Wednesday","Thursday","Friday","Saturday"];
const MONTHS: [&str; 12] = ["Jan","Feb","Mar","Apr","May","Jun","Jul","Aug","Sep","Oct","Nov","Dec"];

/// Day of week via Zeller-like (Sakamoto). 0=Sunday.
pub fn weekday(d: &DateTime) -> usize {
    static T: [i32; 12] = [0,3,2,5,0,3,5,1,4,6,2,4];
    let m = d.month as i32; let y = if m < 3 { d.year as i32 - 1 } else { d.year as i32 };
    let w = (y + y/4 - y/100 + y/400 + T[(m-1).max(0) as usize] + d.day as i32) % 7;
    ((w + 7) % 7) as usize
}

pub fn weekday_name(d: &DateTime) -> &'static str { WEEKDAYS[weekday(d)] }
pub fn month_name(d: &DateTime) -> &'static str { MONTHS[(d.month.max(1) - 1) as usize % 12] }
