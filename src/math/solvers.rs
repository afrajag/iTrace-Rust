pub struct Solvers;

impl Solvers {
    /// Solve ax^2 + bx + c = 0. Returns sorted roots or None if no real solutions.
    pub fn solve_quadric(a: f64, b: f64, c: f64) -> Option<[f64; 2]> {
        let mut disc = b * b - 4.0 * a * c;
        if disc < 0.0 {
            return None;
        }
        disc = disc.sqrt();
        let q = if b < 0.0 { -0.5 * (b - disc) } else { -0.5 * (b + disc) };
        let t0 = q / a;
        let t1 = c / q;
        if t0 > t1 {
            Some([t1, t0])
        } else {
            Some([t0, t1])
        }
    }

    /// Solve quartic ax^4 + bx^3 + cx^2 + dx + e = 0. Returns sorted real roots.
    pub fn solve_quartic(a: f64, b: f64, c: f64, d: f64, e: f64) -> Option<Vec<f64>> {
        let inva = 1.0 / a;
        let c1 = b * inva;
        let c2 = c * inva;
        let c3 = d * inva;
        let c4 = e * inva;

        let c12 = c1 * c1;
        let p = -0.375 * c12 + c2;
        let q = 0.125 * c12 * c1 - 0.5 * c1 * c2 + c3;
        let r = -0.011_718_75 * c12 * c12 + 0.0625 * c12 * c2 - 0.25 * c1 * c3 + c4;
        let z = solve_cubic_for_quartic(-0.5 * p, -r, 0.5 * r * p - 0.125 * q * q);

        let mut d1 = 2.0 * z - p;
        if d1 < 0.0 {
            if d1 > 1.0e-10 {
                d1 = 0.0;
            } else {
                return None;
            }
        }

        let d2;
        if d1 < 1.0e-10 {
            d2 = z * z - r;
            if d2 < 0.0 {
                return None;
            }
            d1 = 0.0;
        } else {
            d1 = d1.sqrt();
            d2 = 0.5 * q / d1;
        }

        let q1 = d1 * d1;
        let q2 = -0.25 * c1;
        let mut pm = q1 - 4.0 * (z - d2);
        let mut pp = q1 - 4.0 * (z + d2);

        let mut results = Vec::new();
        if pm >= 0.0 {
            pm = pm.sqrt();
            results.push(-0.5 * (d1 + pm) + q2);
            results.push(-0.5 * (d1 - pm) + q2);
        }
        if pp >= 0.0 {
            pp = pp.sqrt();
            results.push(0.5 * (d1 - pp) + q2);
            results.push(0.5 * (d1 + pp) + q2);
        }

        if results.is_empty() {
            None
        } else {
            results.sort_by(|a, b| a.partial_cmp(b).unwrap());
            Some(results)
        }
    }
}

fn solve_cubic_for_quartic(p: f64, q: f64, r: f64) -> f64 {
    let a2 = p * p;
    let qv = (a2 - 3.0 * q) / 9.0;
    let rv = (p * (a2 - 4.5 * q) + 13.5 * r) / 27.0;
    let q3 = qv * qv * qv;
    let r2 = rv * rv;
    let d = q3 - r2;
    let an = p / 3.0;
    if d >= 0.0 {
        let d_norm = rv / q3.sqrt();
        let theta = d_norm.acos() / 3.0;
        let sq = -2.0 * qv.sqrt();
        sq * theta.cos() - an
    } else {
        let sq = ((r2 - q3).sqrt() + rv.abs()).powf(1.0 / 3.0);
        if rv < 0.0 {
            (sq + qv / sq) - an
        } else {
            -(sq + qv / sq) - an
        }
    }
}
