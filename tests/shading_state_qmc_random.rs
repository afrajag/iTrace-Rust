use itrace::core::ShadingState;
use itrace::math::qmc;

fn assert_close(a: f64, b: f64) {
    let diff = (a - b).abs();
    assert!(diff < 1e-12, "{a} != {b} (diff={diff})");
}

#[test]
fn get_random_inf_matches_java_formulas() {
    // Mirror the Java logic:
    // qmcD0I = halton(d, i)
    // qmcD1I = halton(d + 1, i)
    // getRandom(j, 0) = mod1(qmcD0I + halton(0, j))
    // getRandom(j, 1) = mod1(qmcD1I + halton(1, j))
    // getRandom(j, dim>=2) = mod1(halton(d+dim, i) + halton(dim, j))
    let mut s = ShadingState::default();
    s.set_qmc(1234, 7);

    let j = 42;

    let qmc_d0i = qmc::halton(7, 1234);
    let qmc_d1i = qmc::halton(8, 1234);

    assert_close(s.get_random_inf(j, 0), qmc::mod1(qmc_d0i + qmc::halton(0, j)));
    assert_close(s.get_random_inf(j, 1), qmc::mod1(qmc_d1i + qmc::halton(1, j)));
    assert_close(
        s.get_random_inf(j, 2),
        qmc::mod1(qmc::halton((7 + 2) as usize, 1234) + qmc::halton(2, j)),
    );
    assert_close(
        s.get_random_inf(j, 5),
        qmc::mod1(qmc::halton((7 + 5) as usize, 1234) + qmc::halton(5, j)),
    );
}

#[test]
fn get_random_finite_matches_java_formulas() {
    // Java getRandom(j, dim, n):
    // dim=0: mod1(qmcD0I + j/n)
    // dim=1: mod1(qmcD1I + halton(0, j))
    // dim>=2: mod1(halton(d+dim, i) + halton(dim-1, j))
    let mut s = ShadingState::default();
    s.set_qmc(999, 4);

    let j = 3;
    let n = 16;

    let qmc_d0i = qmc::halton(4, 999);
    let qmc_d1i = qmc::halton(5, 999);

    assert_close(s.get_random(j, 0, n), qmc::mod1(qmc_d0i + (j as f64 / n as f64)));
    assert_close(s.get_random(j, 1, n), qmc::mod1(qmc_d1i + qmc::halton(0, j)));
    assert_close(
        s.get_random(j, 2, n),
        qmc::mod1(qmc::halton((4 + 2) as usize, 999) + qmc::halton((2 - 1) as usize, j)),
    );
}
