//! **Tweening** — smooth animation. macOS-style spring/bounce + Windows 7
//! smooth ease + slide. Pure `no_std`, no per-frame allocation.

#![allow(dead_code)]

pub const F32_ONE: f32 = 1.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Easing {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    CubicIn,
    CubicOut,
    CubicInOut,
    /// Windows 7 Aero smooth.
    QuadOut,
    /// macOS "back" overshoot.
    BackOut,
    /// macOS bounce.
    BounceOut,
    /// macOS elastic spring.
    ElasticOut,
    /// damped spring to target (macOS Liquid Glass).
    Spring,
}

#[inline]
fn clamp01(t: f32) -> f32 { if t < 0.0 { 0.0 } else if t > 1.0 { 1.0 } else { t } }

pub fn ease(e: Easing, t: f32) -> f32 {
    let t = clamp01(t);
    match e {
        Easing::Linear => t,
        Easing::EaseIn => t * t,
        Easing::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
        Easing::EaseInOut => { if t < 0.5 { 2.0 * t * t } else { 1.0 - (-2.0 * t + 2.0) * (-2.0 * t + 2.0) / 2.0 } }
        Easing::CubicIn => t * t * t,
        Easing::CubicOut => { let u = 1.0 - t; 1.0 - u * u * u }
        Easing::CubicInOut => { if t < 0.5 { 4.0 * t * t * t } else { { let u = -2.0 * t + 2.0; 1.0 - u * u * u / 2.0 } } }
        Easing::QuadOut => 1.0 - (1.0 - t) * (1.0 - t),
        Easing::BackOut => {
            let c1 = 1.70158; let c3 = c1 + 1.0;
            { let u = t - 1.0; 1.0 + c3 * u * u * u + c1 * u * u }
        }
        Easing::BounceOut => bounce_out(t),
        Easing::ElasticOut => {
            if t <= 0.0 { 0.0 } else if t >= 1.0 { 1.0 } else {
                let c4 = (2.0 * core::f32::consts::PI) / 3.0;
                powf(2.0, -10.0 * t) * sin((t * 10.0 - 0.75) * c4) + 1.0
            }
        }
        Easing::Spring => spring(t),
    }
}

fn bounce_out(t: f32) -> f32 {
    let n1 = 7.5625; let d1 = 2.75;
    if t < 1.0 / d1 { n1 * t * t }
    else if t < 2.0 / d1 { let t = t - 1.5 / d1; n1 * t * t + 0.75 }
    else if t < 2.5 / d1 { let t = t - 2.25 / d1; n1 * t * t + 0.9375 }
    else { let t = t - 2.625 / d1; n1 * t * t + 0.984375 }
}

/// damped spring settling to 1 (macOS feel).
fn spring(t: f32) -> f32 {
    if t >= 1.0 { return 1.0; }
    let damping = 0.35; let freq = 5.5;
    let e = expf(-damping * 10.0 * t);
    1.0 - e * cos(freq * t * core::f32::consts::PI) * (1.0 - t) - (1.0 - e) * 0.0
}

// minimal libm replacements (no_std, no libm) for elastic
fn sin(x: f32) -> f32 {
    // Taylor around reduced argument
    let pi = core::f32::consts::PI;
    let mut x = x % (2.0 * pi);
    if x > pi { x -= 2.0 * pi; } else if x < -pi { x += 2.0 * pi; }
    let x2 = x * x;
    x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0)))
}
fn cos(x: f32) -> f32 { sin(x + core::f32::consts::FRAC_PI_2) }
/// e^x (series).
fn expf(x: f32) -> f32 {
    let mut sum = 1.0; let mut term = 1.0;
    for n in 1..14 { term *= x / n as f32; sum += term; }
    sum
}

fn powf(base: f32, exp: f32) -> f32 {
    // integer exponent fast path + crude fractional via exp/log not needed here
    let e = exp as i32;
    if (exp - e as f32).abs() < 1e-4 {
        let mut r = 1.0; let mut b = base; let mut n = e.unsigned_abs();
        while n > 0 { if n & 1 == 1 { r *= b; } b *= b; n >>= 1; }
        if e < 0 { 1.0 / r } else { r }
    } else {
        // approximate base^exp = 2^(exp*log2(base)); base==2 or e handled above for our uses
        if base == 2.0 { powf2(exp) } else { 1.0 }
    }
}
fn powf2(exp: f32) -> f32 {
    // 2^exp via integer + fractional poly
    let i = exp as i32;
    let frac = exp - i as f32;
    let base = if i >= 0 { (1u32 << (i.min(15) as u32)) as f32 } else { 1.0 / (1u32 << ((-i).min(15) as u32)) as f32 };
    // 2^frac ~= 1 + frac*ln2 + (frac*ln2)^2/2
    let ln2 = 0.6931472; let x = frac * ln2;
    base * (1.0 + x + x * x / 2.0 + x * x * x / 6.0)
}

#[derive(Clone, Copy)]
pub struct Tween {
    pub from: f32,
    pub to: f32,
    pub value_cur: f32,
    pub duration_ms: u32,
    pub elapsed_ms: u32,
    pub easing: Easing,
    pub delay_ms: u32,
}

impl Tween {
    pub const fn new(from: f32, to: f32, duration_ms: u32, easing: Easing) -> Self {
        Tween { from, to, value_cur: from, duration_ms, elapsed_ms: 0, easing, delay_ms: 0 }
    }
    pub const fn idle(v: f32) -> Self { Tween { from: v, to: v, value_cur: v, duration_ms: 1, elapsed_ms: 1, easing: Easing::Linear, delay_ms: 0 } }

    /// Retarget: tween smoothly from current value to `to`.
    pub fn to(&mut self, to: f32, duration_ms: u32, easing: Easing) {
        self.from = self.value();
        self.to = to;
        self.duration_ms = duration_ms.max(1);
        self.elapsed_ms = 0;
        self.easing = easing;
    }
    pub fn set_now(&mut self, v: f32) { self.from = v; self.to = v; self.value_cur = v; self.elapsed_ms = self.duration_ms; }

    pub fn update(&mut self, dt_ms: u32) {
        self.elapsed_ms = self.elapsed_ms.saturating_add(dt_ms);
        self.value_cur = self.value();
    }

    pub fn value(&self) -> f32 {
        let elapsed = self.elapsed_ms.saturating_sub(self.delay_ms);
        if elapsed == 0 { return self.from; }
        if elapsed >= self.duration_ms { return self.to; }
        let t = elapsed as f32 / self.duration_ms as f32;
        self.from + (self.to - self.from) * ease(self.easing, t)
    }

    pub fn is_done(&self) -> bool { self.elapsed_ms >= self.duration_ms + self.delay_ms }
    pub fn target(&self) -> f32 { self.to }
}
