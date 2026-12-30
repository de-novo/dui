use super::{dui_idle_claim, dui_idle_register, dui_idle_remaining, dui_idle_timeout, instants};

#[test]
fn a_timeout_can_be_a_fraction_but_not_negative_or_endless() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.5] {
        assert_eq!(dui_idle_timeout(bad), -1);
    }
    assert_eq!(dui_idle_timeout(0.125), 1);
    assert_eq!(dui_idle_timeout(-0.), 0);
}

#[test]
fn an_idle_pair_can_be_claimed_only_once() {
    dui_idle_register(0, 1);
    assert!(super::IDLE.with_borrow(|book| !book.contains_key(&0)));
    dui_idle_register(1, 2);
    dui_idle_register(3, 0);
    for unknown in [0., -1., 1.5, f64::NAN, 4_294_967_297., 2.] {
        assert_eq!(dui_idle_claim(unknown), -1.);
    }
    assert_eq!(dui_idle_claim(1.), 2.);
    assert_eq!(dui_idle_claim(1.), -1.);
    assert_eq!(dui_idle_claim(3.), 0.);
    instants::dui_clock_advance(12.);
    assert_eq!(dui_idle_remaining(11.), 0.);
    assert_eq!(dui_idle_remaining(12.75), 0.75);
}
