/// Ограничивает сигнал потока диапазоном 0..=1.
pub fn clamp_flow(flow: f64) -> f64 {
    flow.clamp(0.0, 1.0)
}

/// Переводит скорость в байт/с в сигнал волны: `1 - exp(-bps / 80000)`.
pub fn flow_from_bytes(bytes_per_second: f64) -> f64 {
    1.0 - (-bytes_per_second.max(0.0) / 80_000.0).exp()
}

/// Высота гребня волны. Поток выше 1 не увеличивает волну дальше полного канала.
pub fn crest(flow: f64, milliseconds: f64, animate: bool) -> f64 {
    let shown = clamp_flow(flow);
    let crest = 10.0 + shown * 120.0;
    if !animate {
        return crest;
    }
    let pump = 0.72 + 0.28 * (milliseconds / 700.0).sin();
    crest * pump
}

/// Толщина нижней линии волны.
pub fn line(flow: f64, milliseconds: f64, animate: bool) -> f64 {
    if clamp_flow(flow) <= 0.0 {
        return 1.5;
    }
    4.0 + crest(flow, milliseconds, animate) * 0.42
}

#[cfg(test)]
mod tests {
    use super::{crest, flow_from_bytes, line};

    #[test]
    fn crest_and_line_at_flow() {
        let cases = [(0.0, 7.2, 1.5), (100.0, 93.6, 43.312), (1000.0, 93.6, 43.312)];
        for (flow, expected_crest, expected_line) in cases {
            assert!((crest(flow, 0.0, true) - expected_crest).abs() < 0.001);
            assert!((line(flow, 0.0, true) - expected_line).abs() < 0.001);
        }
    }

    #[test]
    fn reduced_motion_skips_the_sine_pump() {
        assert!((crest(1.0, 0.0, false) - 130.0).abs() < 0.001);
        assert!((line(1.0, 0.0, false) - (4.0 + 130.0 * 0.42)).abs() < 0.001);
        assert!((line(0.0, 0.0, false) - 1.5).abs() < 0.001);
    }

    #[test]
    fn flow_grows_with_traffic_and_stays_below_one() {
        assert!(flow_from_bytes(0.0).abs() < 1e-9);
        let mid = flow_from_bytes(80_000.0);
        assert!((mid - (1.0 - (-1.0f64).exp())).abs() < 1e-9);
        assert!(flow_from_bytes(1_000_000.0) < 1.0);
    }
}
