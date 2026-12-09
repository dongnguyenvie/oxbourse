//! Money contract (EXC-10, EXC-11, EXC-12): display round trips, explicit rounding and its
//! remainder, ticks, overflow and the JSON shape.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use oxb_kernel_money::{
    Amount, Decimal, MoneyError, Price, Rounding, Scale, from_display, to_display,
};

fn d(s: &str) -> Decimal {
    s.parse().unwrap()
}

fn scale(n: u8) -> Scale {
    Scale::new(n).unwrap()
}

#[test]
fn display_round_trips_for_edge_amounts_at_every_scale() {
    let samples = [
        0,
        1,
        -1,
        9,
        10,
        999_999,
        1_000_000,
        1_500_000,
        -1_500_000,
        i128::MAX,
        i128::MIN + 1,
        i128::MIN,
        10_i128.pow(30),
        -(10_i128.pow(30)) - 7,
    ];
    for decimals in 0..=Scale::MAX {
        let s = scale(decimals);
        for m in samples {
            let a = Amount::from_minor(m);
            let text = to_display(a, s);
            assert_eq!(
                from_display(&text, s),
                Ok(a),
                "scale {decimals} minor {m} text {text}"
            );
        }
    }
}

#[test]
fn display_shapes() {
    assert_eq!(
        to_display(Amount::from_minor(1_500_000), scale(6)),
        "1.500000"
    );
    assert_eq!(to_display(Amount::from_minor(1), scale(6)), "0.000001");
    assert_eq!(to_display(Amount::from_minor(-1), scale(6)), "-0.000001");
    assert_eq!(to_display(Amount::from_minor(42), scale(0)), "42");
    assert_eq!(to_display(Amount::ZERO, scale(18)), "0.000000000000000000");
    assert_eq!(
        to_display(Amount::from_minor(10_i128.pow(18)), scale(18)),
        "1.000000000000000000"
    );
}

#[test]
fn from_display_refuses_bad_text_and_extra_precision() {
    let s = scale(6);
    for bad in [
        "", ".", "1.", ".5", "-", "+1", "1e3", "1,5", " 1", "1 ", "--1", "1.2.3", "0x10",
    ] {
        assert_eq!(from_display(bad, s), Err(MoneyError::Invalid), "{bad:?}");
    }
    assert_eq!(from_display("0.0000001", s), Err(MoneyError::TooPrecise));
    // trailing zeros past the scale are not precision
    assert_eq!(
        from_display("1.50000000", s),
        Ok(Amount::from_minor(1_500_000))
    );
    assert_eq!(from_display("1", s), Ok(Amount::from_minor(1_000_000)));
    assert_eq!(from_display("-0", s), Ok(Amount::ZERO));
    assert_eq!(
        from_display("999999999999999999999999999999999999999999", s),
        Err(MoneyError::Overflow)
    );
}

#[test]
fn scale_limit() {
    assert!(Scale::new(Scale::MAX).is_ok());
    assert_eq!(Scale::new(Scale::MAX + 1), Err(MoneyError::ScaleTooLarge));
    assert_eq!(scale(6).unit(), 1_000_000);
    assert_eq!(scale(0).unit(), 1);
}

#[test]
fn checked_arithmetic_refuses_overflow() {
    let max = Amount::from_minor(i128::MAX);
    assert_eq!(
        max.checked_add(Amount::from_minor(1)),
        Err(MoneyError::Overflow)
    );
    assert_eq!(
        Amount::from_minor(i128::MIN).checked_sub(Amount::from_minor(1)),
        Err(MoneyError::Overflow)
    );
    assert_eq!(
        Amount::from_minor(i128::MIN).checked_neg(),
        Err(MoneyError::Overflow)
    );
    assert_eq!(
        Amount::from_minor(5).checked_sub(Amount::from_minor(8)),
        Ok(Amount::from_minor(-3))
    );
    assert!(Amount::from_minor(-3).is_negative());
    assert!(!Amount::ZERO.is_negative());
}

#[test]
fn rounding_directions_favour_the_house() {
    assert_eq!(Rounding::AGAINST_MEMBER_DEBIT, Rounding::Up);
    assert_eq!(Rounding::AGAINST_MEMBER_CREDIT, Rounding::Down);
    // 10 minor * 0.0015 = 0.015 minor
    let fee = Amount::from_minor(10)
        .mul_rate(d("0.0015"), Rounding::Up)
        .unwrap();
    assert_eq!(fee.amount, Amount::from_minor(1));
    assert_eq!(fee.remainder, d("0.985"));
    let pay = Amount::from_minor(10)
        .mul_rate(d("0.0015"), Rounding::Down)
        .unwrap();
    assert_eq!(pay.amount, Amount::ZERO);
    assert_eq!(pay.remainder, d("-0.015"));
}

#[test]
fn rounding_identity_exact_equals_rounded_minus_remainder() {
    let rates = ["0.0015", "0.0001", "1.95", "0.333333", "2", "0"];
    for minor in [0_i128, 1, 7, 999, 123_456_789, 10_i128.pow(20)] {
        for rate in rates {
            for rounding in [Rounding::Up, Rounding::Down] {
                let r = Amount::from_minor(minor)
                    .mul_rate(d(rate), rounding)
                    .unwrap();
                let exact = Decimal::from_i128_with_scale(minor, 0) * d(rate);
                let rounded = Decimal::from_i128_with_scale(r.amount.minor(), 0);
                assert_eq!(
                    exact,
                    rounded - r.remainder,
                    "{minor} * {rate} {rounding:?}"
                );
                match rounding {
                    Rounding::Down => {
                        assert!(r.remainder <= Decimal::ZERO || r.remainder.is_zero());
                    }
                    Rounding::Up => assert!(r.remainder >= Decimal::ZERO),
                }
            }
        }
    }
}

#[test]
fn from_major_and_to_major() {
    let s = scale(6);
    let r = Amount::from_major(d("1.5"), s, Rounding::Down).unwrap();
    assert_eq!(r.amount, Amount::from_minor(1_500_000));
    assert!(r.remainder.is_zero());
    // sub-minor part rounds in the named direction
    let up = Amount::from_major(d("0.0000011"), s, Rounding::Up).unwrap();
    let down = Amount::from_major(d("0.0000011"), s, Rounding::Down).unwrap();
    assert_eq!(up.amount, Amount::from_minor(2));
    assert_eq!(down.amount, Amount::from_minor(1));
    assert_eq!(Amount::from_minor(1_500_000).to_major(s).unwrap(), d("1.5"));
    // negatives floor/ceil toward the named infinity
    assert_eq!(
        Amount::from_major(d("-0.0000011"), s, Rounding::Down)
            .unwrap()
            .amount,
        Amount::from_minor(-2)
    );
    assert_eq!(
        Amount::from_major(d("-0.0000011"), s, Rounding::Up)
            .unwrap()
            .amount,
        Amount::from_minor(-1)
    );
    // beyond a Decimal's 96-bit mantissa
    assert_eq!(
        Amount::from_minor(i128::MAX).to_major(s),
        Err(MoneyError::Overflow)
    );
}

#[test]
fn json_is_a_string_of_minor_units() {
    let a = Amount::from_minor(i128::MAX);
    let json = serde_json::to_string(&a).unwrap();
    assert_eq!(json, format!("\"{}\"", i128::MAX));
    assert_eq!(serde_json::from_str::<Amount>(&json).unwrap(), a);
    assert_eq!(
        "-1500000".parse::<Amount>(),
        Ok(Amount::from_minor(-1_500_000))
    );
    for bad in ["\"\"", "\"-\"", "\"1.5\"", "\"1e3\"", "1500000"] {
        assert!(serde_json::from_str::<Amount>(bad).is_err(), "{bad}");
    }
    assert!(serde_json::from_str::<Amount>(&format!("\"{}0\"", i128::MAX)).is_err());
}

#[test]
fn price_on_tick() {
    let tick = d("0.01");
    assert_eq!(
        Price::on_tick(d("100.25"), tick).unwrap().value(),
        d("100.25")
    );
    assert_eq!(Price::on_tick(d("100.255"), tick), Err(MoneyError::OffTick));
    assert_eq!(
        Price::on_tick(Decimal::ZERO, tick),
        Err(MoneyError::OffTick)
    );
    assert_eq!(Price::on_tick(d("-1"), tick), Err(MoneyError::OffTick));
    assert_eq!(
        Price::on_tick(d("1"), Decimal::ZERO),
        Err(MoneyError::OffTick)
    );
}

#[test]
fn price_snap_directions() {
    let tick = d("0.5");
    assert_eq!(
        Price::snap(d("10.3"), tick, Rounding::Down)
            .unwrap()
            .value(),
        d("10")
    );
    assert_eq!(
        Price::snap(d("10.3"), tick, Rounding::Up).unwrap().value(),
        d("10.5")
    );
    assert_eq!(
        Price::snap(d("10.5"), tick, Rounding::Up).unwrap().value(),
        d("10.5")
    );
    // snapping down to zero is not a price
    assert_eq!(
        Price::snap(d("0.2"), tick, Rounding::Down),
        Err(MoneyError::OffTick)
    );
    assert_eq!(
        Price::snap(d("1"), Decimal::ZERO, Rounding::Up),
        Err(MoneyError::OffTick)
    );
}

#[test]
fn price_json_is_a_decimal_string() {
    let p = Price::on_tick(d("65000.10"), d("0.01")).unwrap();
    let json = serde_json::to_string(&p).unwrap();
    assert_eq!(json, "\"65000.1\"");
    assert_eq!(serde_json::from_str::<Price>(&json).unwrap(), p);
    // equal values compare equal whatever their trailing zeros
    assert_eq!(
        Price::on_tick(d("1.50"), d("0.01")).unwrap(),
        Price::on_tick(d("1.5"), d("0.01")).unwrap()
    );
}

#[test]
fn display_edges_of_i128() {
    let s = scale(0);
    assert_eq!(
        from_display("170141183460469231731687303715884105728", s),
        Err(MoneyError::Overflow),
        "i128::MAX + 1"
    );
    assert_eq!(
        from_display("-170141183460469231731687303715884105729", s),
        Err(MoneyError::Overflow),
        "i128::MIN - 1"
    );
}
