use std::sync::OnceLock;

use crate::system::ui::{Module, UI};

pub const MAX_SIGMA_ORDER: usize = 15;
const NUM: usize = 128;
const FIBONACCI_LEN: usize = 47;

struct QmcTables {
    sigma: Vec<Vec<i32>>,
    primes: [i32; NUM],
    fibonacci: [i32; FIBONACCI_LEN],
    fibonacci_inv: [f64; FIBONACCI_LEN],
    korobov: [f64; NUM],
}

fn tables() -> &'static QmcTables {
    static TABLES: OnceLock<QmcTables> = OnceLock::new();
    TABLES.get_or_init(|| {
        UI::print_info(Module::QMC, "Initializing Faure scrambling tables ...");
        let mut primes = [0i32; NUM];
        primes[0] = 2;
        for i in 1..NUM {
            primes[i] = next_prime(primes[i - 1]);
        }
        let max_prime = *primes.last().unwrap() as usize;
        let mut table: Vec<Vec<i32>> = vec![Vec::new(); max_prime + 1];
        table[2] = vec![0, 1];
        for i in 3..=max_prime {
            if (i & 1) == 0 {
                let prev = table[i >> 1].clone();
                let mut current = vec![0; i];
                for (j, v) in prev.iter().enumerate() {
                    current[j] = 2 * v;
                }
                for (j, v) in prev.iter().enumerate() {
                    current[prev.len() + j] = 2 * v + 1;
                }
                table[i] = current;
            } else {
                let prev = table[i - 1].clone();
                let med = (i - 1) >> 1;
                let mut current = vec![0; i];
                for j in 0..med {
                    current[j] = prev[j] + if prev[j] >= med as i32 { 1 } else { 0 };
                }
                current[med] = med as i32;
                for j in 0..med {
                    current[med + j + 1] = prev[j + med] + if prev[j + med] >= med as i32 { 1 } else { 0 };
                }
                table[i] = current;
            }
        }
        let mut sigma: Vec<Vec<i32>> = vec![Vec::new(); NUM];
        for i in 0..NUM {
            let p = primes[i] as usize;
            sigma[i] = table[p].clone();
        }
        UI::print_info(Module::QMC, "Initializing lattice tables ...");
        let mut fibonacci = [0i32; FIBONACCI_LEN];
        let mut fibonacci_inv = [0.0f64; FIBONACCI_LEN];
        fibonacci[0] = 0;
        fibonacci[1] = 1;
        for i in 2..FIBONACCI_LEN {
            fibonacci[i] = fibonacci[i - 1] + fibonacci[i - 2];
            fibonacci_inv[i] = 1.0 / fibonacci[i] as f64;
        }
        let mut korobov = [0.0f64; NUM];
        korobov[0] = 1.0;
        for i in 1..NUM {
            korobov[i] = 203.0 * korobov[i - 1];
        }
        QmcTables { sigma, primes, fibonacci, fibonacci_inv, korobov }
    })
}

fn next_prime(mut p: i32) -> i32 {
    p = p + (p & 1) + 1;
    loop {
        let mut div = 3;
        let mut is_prime = true;
        while is_prime && (div * div) <= p {
            is_prime = (p % div) != 0;
            div += 2;
        }
        if is_prime {
            return p;
        }
        p += 2;
    }
}

pub fn ri_vdc(bits: i32, r: i32) -> f64 {
    // Match Java exactly: all bit operations are on 32-bit unsigned values,
    // and all right shifts are logical (>>>).
    let mut x = bits as u32;
    x = (x << 16) | (x >> 16);
    x = ((x & 0x00ff00ff) << 8) | ((x & 0xff00ff00) >> 8);
    x = ((x & 0x0f0f0f0f) << 4) | ((x & 0xf0f0f0f0) >> 4);
    x = ((x & 0x33333333) << 2) | ((x & 0xcccccccc) >> 2);
    x = ((x & 0x55555555) << 1) | ((x & 0xaaaaaaaa) >> 1);
    x ^= r as u32;
    (x as f64) / 0x1_0000_0000u64 as f64
}

pub fn ri_s(mut i: i32, mut r: i32) -> f64 {
    let mut v: i32 = 1 << 31;
    while i != 0 {
        if (i & 1) != 0 {
            r ^= v;
        }
        i >>= 1;
        v ^= v >> 1;
    }
    (r as u32 as f64) / 0x1_0000_0000u64 as f64
}

pub fn ri_lp(mut i: i32, mut r: i32) -> f64 {
    let mut v: i32 = 1 << 31;
    while i != 0 {
        if (i & 1) != 0 {
            r ^= v;
        }
        i >>= 1;
        v |= v >> 1;
    }
    (r as u32 as f64) / 0x1_0000_0000u64 as f64
}

pub fn halton(d: usize, mut i: i32) -> f64 {
    // Guard against invalid dimensions by falling back to base-2 Van der Corput.
    let t = tables();
    if d >= t.sigma.len() {
        return ri_vdc(i, 0);
    }

    // Clamp negative indices to zero to avoid underflowing during digit extraction.
    if i < 0 {
        i = 0;
    }

    match d {
        0 => {
            // Use unsigned math so right shifts match Java's >>>.
            let mut x = i as u32;
            x = (x << 16) | (x >> 16);
            x = ((x & 0x00ff00ff) << 8) | ((x & 0xff00ff00) >> 8);
            x = ((x & 0x0f0f0f0f) << 4) | ((x & 0xf0f0f0f0) >> 4);
            x = ((x & 0x33333333) << 2) | ((x & 0xcccccccc) >> 2);
            x = ((x & 0x55555555) << 1) | ((x & 0xaaaaaaaa) >> 1);
            return (x as f64) / 0x1_0000_0000u64 as f64;
        }
        1 => {
            let mut v = 0.0;
            let inv = 1.0 / 3.0;
            let mut p = inv;
            let mut n = i;
            while n != 0 {
                v += (n % 3) as f64 * p;
                p *= inv;
                n /= 3;
            }
            return v;
        }
        _ => {}
    }
    let base = t.primes[d] as i32;
    let perm = &t.sigma[d];
    let mut v = 0.0;
    let inv = 1.0 / base as f64;
    let mut p = inv;
    let mut n = i;
    while n != 0 {
        v += perm[(n % base) as usize] as f64 * p;
        p *= inv;
        n /= base;
    }
    v
}

pub fn mod1(x: f64) -> f64 {
    x - x.floor()
}

pub fn sigma(i: i32, order: usize) -> i32 {
    assert!(order > 0 && order < 32);
    assert!(i >= 0 && i < (1 << order));
    // Java uses unsigned right shift (>>>). Use u32 to match.
    let mut x = i as u32;
    x = (x << 16) | (x >> 16);
    x = ((x & 0x00ff00ff) << 8) | ((x & 0xff00ff00) >> 8);
    x = ((x & 0x0f0f0f0f) << 4) | ((x & 0xf0f0f0f0) >> 4);
    x = ((x & 0x33333333) << 2) | ((x & 0xcccccccc) >> 2);
    x = ((x & 0x55555555) << 1) | ((x & 0xaaaaaaaa) >> 1);
    (x >> (32 - order)) as i32
}

pub fn get_fibonacci_rank(n: i32) -> usize {
    let t = tables();
    let mut k = 3usize;
    while t.fibonacci[k] <= n {
        k += 1;
    }
    k - 1
}

pub fn fibonacci(k: usize) -> i32 {
    tables().fibonacci[k]
}

pub fn fibonacci_lattice(k: usize, i: i32, d: usize) -> f64 {
    let t = tables();
    if d == 0 {
        i as f64 * t.fibonacci_inv[k]
    } else {
        mod1((i * t.fibonacci[k - 1]) as f64 * t.fibonacci_inv[k])
    }
}

pub fn reduced_cp_rotation(k: usize, d: usize, x0: f64, x1: f64) -> f64 {
    let t = tables();
    let mut j1 = t.fibonacci[2 * ((k - 1) >> 2) + 1];
    let mut j2 = t.fibonacci[2 * ((k + 1) >> 2)];
    if d == 1 {
        j1 = (j1 * t.fibonacci[k - 1]) % t.fibonacci[k];
        j2 = (j2 * t.fibonacci[k - 1]) % t.fibonacci[k] - t.fibonacci[k];
    }
    (x0 * j1 as f64 + x1 * j2 as f64) * t.fibonacci_inv[k]
}

pub fn korobov_lattice(m: usize, i: i32, d: usize) -> f64 {
    mod1(i as f64 * tables().korobov[d] / (1 << m) as f64)
}
