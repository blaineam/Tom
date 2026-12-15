//! The bits of JavaScript number behaviour the engine's output depends on.

/// `Math.round`: halves go up (toward +infinity), unlike Rust's `round`.
pub fn round(x: f64) -> f64 {
    if !x.is_finite() { return x; }
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// `Math.sign`.
pub fn sign(x: f64) -> f64 { if x > 0.0 { 1.0 } else if x < 0.0 { -1.0 } else { x } }

/// `String(n)` for the numbers a tag can be (integers below 1e21); other values use Rust's shortest form.
pub fn num_to_string(n: f64) -> String {
    if n == 0.0 { return "0".into(); }
    if n.fract() == 0.0 && n.abs() < 1e21 { return format!("{:.0}", n); }
    format!("{}", n)
}

/// `Number(x).toFixed(2)` parsed back: JS rounds an exact tie up, Rust rounds it to even.
pub fn to_fixed2(x: f64) -> f64 {
    let exact = format!("{:.80}", x); // Rust prints the exact binary expansion
    let dot = exact.find('.').unwrap();
    let tail = &exact[dot + 3..];
    let mut s = exact[..dot + 3].to_string();
    let tie = tail.starts_with('5') && tail[1..].bytes().all(|b| b == b'0');
    if tie && x >= 0.0 { // round the tie up: bump the last digit string by 0.01
        let v: f64 = s.parse().unwrap();
        s = format!("{:.2}", v + 0.01);
    } else {
        s = format!("{:.2}", x);
    }
    s.parse().unwrap()
}

// ── sin: fdlibm, as V8 ships it, so notes cannot depend on which libm an OS has ──────────────────────────────
const S1: f64 = -1.66666666666666324348e-01;
const S2: f64 = 8.33333333332248946124e-03;
const S3: f64 = -1.98412698298579493134e-04;
const S4: f64 = 2.75573137070700676789e-06;
const S5: f64 = -2.50507602534068634195e-08;
const S6: f64 = 1.58969099521155010221e-10;
const C1: f64 = 4.16666666666666019037e-02;
const C2: f64 = -1.38888888888741095749e-03;
const C3: f64 = 2.48015872894767294178e-05;
const C4: f64 = -2.75573143513906633035e-07;
const C5: f64 = 2.08757232129817482790e-09;
const C6: f64 = -1.13596475577881948265e-11;
const INVPIO2: f64 = 6.36619772367581382433e-01;
const PIO2_1: f64 = 1.57079632673412561417e+00;
const PIO2_1T: f64 = 6.07710050650619224932e-11;
const PIO2_2: f64 = 6.07710050630396597660e-11;
const PIO2_2T: f64 = 2.02226624879595063154e-21;
const PIO2_3: f64 = 2.02226624871116645580e-21;
const PIO2_3T: f64 = 8.47842766036889956997e-32;

fn hi(x: f64) -> i32 { (x.to_bits() >> 32) as i32 }
fn from_hi_lo(h: u32, l: u32) -> f64 { f64::from_bits(((h as u64) << 32) | l as u64) }

fn kernel_sin(x: f64, y: f64, iy: i32) -> f64 {
    let ix = hi(x) & 0x7fffffff;
    if ix < 0x3e400000 && (x as i32) == 0 { return x; }
    let z = x * x;
    let v = z * x;
    let r = S2 + z * (S3 + z * (S4 + z * (S5 + z * S6)));
    if iy == 0 { x + v * (S1 + z * r) } else { x - ((z * (0.5 * y - v * r) - y) - v * S1) }
}

fn kernel_cos(x: f64, y: f64) -> f64 {
    let ix = hi(x) & 0x7fffffff;
    if ix < 0x3e400000 && (x as i32) == 0 { return 1.0; }
    let z = x * x;
    let r = z * (C1 + z * (C2 + z * (C3 + z * (C4 + z * (C5 + z * C6)))));
    if ix < 0x3FD33333 { 1.0 - (0.5 * z - (z * r - x * y)) } else {
        let qx = if ix > 0x3fe90000 { 0.28125 } else { from_hi_lo((ix - 0x00200000) as u32, 0) };
        let hz = 0.5 * z - qx;
        let a = 1.0 - qx;
        a - (hz - (z * r - x * y))
    }
}

/// Returns (n, y0, y1) for |x| up to about 2^19 * pi/2; None beyond that.
fn rem_pio2(x: f64) -> Option<(i32, f64, f64)> {
    let hx = hi(x);
    let ix = hx & 0x7fffffff;
    if ix <= 0x3fe921fb { return Some((0, x, 0.0)); }
    if ix < 0x4002d97c {
        if hx > 0 {
            let mut z = x - PIO2_1;
            let (y0, y1);
            if ix != 0x3ff921fb { y0 = z - PIO2_1T; y1 = (z - y0) - PIO2_1T; }
            else { z -= PIO2_2; y0 = z - PIO2_2T; y1 = (z - y0) - PIO2_2T; }
            return Some((1, y0, y1));
        } else {
            let mut z = x + PIO2_1;
            let (y0, y1);
            if ix != 0x3ff921fb { y0 = z + PIO2_1T; y1 = (z - y0) + PIO2_1T; }
            else { z += PIO2_2; y0 = z + PIO2_2T; y1 = (z - y0) + PIO2_2T; }
            return Some((-1, y0, y1));
        }
    }
    if ix <= 0x413921fb {
        let t = x.abs();
        let n = (t * INVPIO2 + 0.5) as i32;
        let fnn = n as f64;
        let mut r = t - fnn * PIO2_1;
        let mut w = fnn * PIO2_1T;
        let y0;
        // fdlibm's quick check (high word of n*pi/2 differs from x's) is an optimisation of the cancellation test below.
        let npio2_hw = |k: i32| (((k as f64) * std::f64::consts::FRAC_PI_2).to_bits() >> 32) as i32;
        if n < 32 && ix != npio2_hw(n) {
            y0 = r - w;
        } else {
            let j = ix >> 20;
            let mut y = r - w;
            let mut i = j - ((hi(y) >> 20) & 0x7ff);
            if i > 16 {
                let mut t2 = r;
                w = fnn * PIO2_2;
                r = t2 - w;
                w = fnn * PIO2_2T - ((t2 - r) - w);
                y = r - w;
                i = j - ((hi(y) >> 20) & 0x7ff);
                if i > 49 {
                    t2 = r;
                    w = fnn * PIO2_3;
                    r = t2 - w;
                    w = fnn * PIO2_3T - ((t2 - r) - w);
                    y = r - w;
                }
            }
            y0 = y;
        }
        let y1 = (r - y0) - w;
        return Some(if hx < 0 { (-n, -y0, -y1) } else { (n, y0, y1) });
    }
    None
}

/// `Math.sin` as V8 computes it.
pub fn sin(x: f64) -> f64 {
    let ix = hi(x) & 0x7fffffff;
    if ix <= 0x3fe921fb { return kernel_sin(x, 0.0, 0); }
    if ix >= 0x7ff00000 { return f64::NAN; }
    match rem_pio2(x) {
        Some((n, y0, y1)) => match n & 3 {
            0 => kernel_sin(y0, y1, 1),
            1 => kernel_cos(y0, y1),
            2 => -kernel_sin(y0, y1, 1),
            _ => -kernel_cos(y0, y1),
        },
        None => x.sin(), // far outside anything the engine asks for
    }
}
