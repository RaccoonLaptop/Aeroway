/// Ступени потолка шкалы скорости, как в рабочей WPF-версии.
const MEGABITS: [f64; 10] = [10.0, 25.0, 50.0, 100.0, 250.0, 500.0, 1000.0, 2500.0, 5000.0, 10000.0];

/// Потолок шкалы: пока пик ниже ступени, потолок остаётся на ней.
pub fn ceiling_megabits(peak_megabits: f64) -> f64 {
    let peak = peak_megabits.max(0.0);
    for step in MEGABITS {
        if peak < step {
            return step;
        }
    }
    MEGABITS[MEGABITS.len() - 1]
}

/// Переводит байты в секунду в мегабиты в секунду.
pub fn megabits_from_bytes(bytes_per_second: f64) -> f64 {
    bytes_per_second.max(0.0) * 8.0 / 1_000_000.0
}

/// Подпись потолка: `10 Мбит` или `1 Гбит`.
pub fn format(megabits: f64) -> String {
    if megabits >= 1000.0 {
        let gigabits = megabits / 1000.0;
        let text = if (gigabits - gigabits.round()).abs() < 0.05 {
            format!("{:.0}", gigabits.round())
        } else {
            format_one_decimal(gigabits)
        };
        return format!("{text} Гбит");
    }
    format!("{:.0} Мбит", megabits)
}

/// Живая подпись скорости: `0.0 Мбит`, `12.4 Мбит`, `120 Мбит`.
pub fn format_live(megabits: f64) -> String {
    let value = megabits.max(0.0);
    if value >= 1000.0 {
        return format(value);
    }
    if value >= 100.0 {
        return format!("{value:.0} Мбит");
    }
    format!("{} Мбит", format_one_decimal(value))
}

fn format_one_decimal(value: f64) -> String {
    let text = format!("{value:.1}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::{ceiling_megabits, format, format_live};

    #[test]
    fn ceiling_steps_up_when_the_peak_reaches_it() {
        assert_eq!(ceiling_megabits(0.0), 10.0);
        assert_eq!(ceiling_megabits(9.9), 10.0);
        assert_eq!(ceiling_megabits(10.0), 25.0);
        assert_eq!(ceiling_megabits(50.0), 100.0);
        assert_eq!(ceiling_megabits(99.9), 100.0);
        assert_eq!(ceiling_megabits(100.0), 250.0);
        assert_eq!(ceiling_megabits(250.0), 500.0);
        assert_eq!(ceiling_megabits(1000.0), 2500.0);
    }

    #[test]
    fn format_uses_megabits_until_a_gigabit() {
        assert_eq!(format(10.0), "10 Мбит");
        assert_eq!(format(100.0), "100 Мбит");
        assert_eq!(format(250.0), "250 Мбит");
        assert_eq!(format(1000.0), "1 Гбит");
        assert_eq!(format(2500.0), "2.5 Гбит");
    }

    #[test]
    fn format_live_shows_the_current_speed() {
        assert_eq!(format_live(0.0), "0 Мбит");
        assert_eq!(format_live(0.4), "0.4 Мбит");
        assert_eq!(format_live(12.4), "12.4 Мбит");
        assert_eq!(format_live(18.6), "18.6 Мбит");
        assert_eq!(format_live(50.0), "50 Мбит");
        assert_eq!(format_live(120.0), "120 Мбит");
    }
}
