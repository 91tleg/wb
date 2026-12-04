/// Converts pump current in mA to lambda.
///
/// Table from page 2 of the [Bosch LSU 4.9 datasheet].
///
/// [Bosch LSU 4.9 datasheet]: https://www.bosch-motorsport.com/content/downloads/Raceparts/Resources/pdf/Data%20Sheet_69034379_Lambda_Sensor_LSU_4.9.pdf#page=2
pub fn from_pump_current(ip_ma: f32) -> Option<f32> {
    const TABLE: [(f32, f32); 24] = [
        (-2.000, 0.650),
        (-1.602, 0.700),
        (-1.243, 0.750),
        (-0.927, 0.800),
        (-0.800, 0.822),
        (-0.652, 0.850),
        (-0.405, 0.900),
        (-0.183, 0.950),
        (-0.106, 0.970),
        (-0.040, 0.990),
        (0.000, 1.003),
        (0.015, 1.010),
        (0.097, 1.050),
        (0.193, 1.100),
        (0.250, 1.132),
        (0.329, 1.179),
        (0.671, 1.429),
        (0.938, 1.701),
        (1.150, 1.990),
        (1.385, 2.434),
        (1.700, 3.413),
        (2.000, 5.391),
        (2.150, 7.506),
        (2.250, 10.119),
    ];

    for pair in TABLE.windows(2) {
        let (x0, y0) = pair[0];
        let (x1, y1) = pair[1];

        if (x0..=x1).contains(&ip_ma) {
            return Some(y0 + (ip_ma - x0) * (y1 - y0) / (x1 - x0));
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_lambda(ip_ma: f32, expected: f32) {
        let actual = from_pump_current(ip_ma).unwrap();
        assert!(
            (actual - expected).abs() < 1e-4,
            "ip {ip_ma}: expected {expected}, got {actual}"
        );
    }

    #[test]
    fn lam_002_interpolates_between_points() {
        assert_lambda(0.056, 1.030);
        assert_lambda(-0.073, 0.980);
    }

    #[test]
    fn lam_002_returns_table_points() {
        assert_lambda(0.0, 1.003);
        assert_lambda(0.671, 1.429);
    }

    #[test]
    fn lam_002_includes_both_table_ends() {
        assert_lambda(-2.0, 0.650);
        assert_lambda(2.25, 10.119);
    }

    #[test]
    fn lam_003_rejects_current_outside_table() {
        for ip_ma in [-2.1, 2.3, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(from_pump_current(ip_ma), None);
        }
    }

    #[test]
    fn lam_003_rejects_nan() {
        assert_eq!(from_pump_current(f32::NAN), None);
    }

    #[test]
    fn lam_002_matches_every_datasheet_point() {
        for (ip_ma, lambda) in [
            (-2.000, 0.650),
            (-1.602, 0.700),
            (-1.243, 0.750),
            (-0.927, 0.800),
            (-0.800, 0.822),
            (-0.652, 0.850),
            (-0.405, 0.900),
            (-0.183, 0.950),
            (-0.106, 0.970),
            (-0.040, 0.990),
            (0.000, 1.003),
            (0.015, 1.010),
            (0.097, 1.050),
            (0.193, 1.100),
            (0.250, 1.132),
            (0.329, 1.179),
            (0.671, 1.429),
            (0.938, 1.701),
            (1.150, 1.990),
            (1.385, 2.434),
            (1.700, 3.413),
            (2.000, 5.391),
            (2.150, 7.506),
            (2.250, 10.119),
        ] {
            assert_lambda(ip_ma, lambda);
        }
    }
}
