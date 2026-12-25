use serde::{Deserialize, Serialize};
use std::time::Instant;

/// Текущая скорость сетевых интерфейсов компьютера.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetSpeed {
    pub rx_bps: f64,
    pub tx_bps: f64,
    pub rx_label: String,
    pub tx_label: String,
    pub total_label: String,
    pub load_ratio: f32,
    pub ceiling_label: String,
}

impl Default for NetSpeed {
    fn default() -> Self {
        Self {
            rx_bps: 0.0,
            tx_bps: 0.0,
            rx_label: format_rate(0.0),
            tx_label: format_rate(0.0),
            total_label: format_rate(0.0),
            load_ratio: 0.0,
            ceiling_label: format_rate(ceiling_bps(0.0)),
        }
    }
}

/// Сэмплер скорости: хранит прошлые счётчики и считает дельту не чаще раза в секунду.
#[derive(Debug, Default)]
pub struct NetFlow {
    last_rx: u64,
    last_tx: u64,
    last_at: Option<Instant>,
    current: NetSpeed,
}

impl NetFlow {
    pub fn snapshot(&mut self) -> NetSpeed {
        let now = Instant::now();
        let due = self
            .last_at
            .map(|prev| now.duration_since(prev).as_secs_f64() >= 1.0)
            .unwrap_or(true);
        if !due {
            return self.current.clone();
        }

        let Some((rx, tx)) = read_counters() else {
            self.last_at = Some(now);
            return self.current.clone();
        };

        if let Some(prev) = self.last_at {
            let seconds = now.duration_since(prev).as_secs_f64().max(0.001);
            let rx_delta = rx.saturating_sub(self.last_rx) as f64;
            let tx_delta = tx.saturating_sub(self.last_tx) as f64;
            let rx_bps = rx_delta / seconds;
            let tx_bps = tx_delta / seconds;
            let total = rx_bps + tx_bps;
            let ceiling = ceiling_bps(total);
            self.current = NetSpeed {
                rx_bps,
                tx_bps,
                rx_label: format_rate(rx_bps),
                tx_label: format_rate(tx_bps),
                total_label: format_rate(total),
                load_ratio: (total / ceiling).clamp(0.0, 1.0) as f32,
                ceiling_label: format_rate(ceiling),
            };
        }

        self.last_rx = rx;
        self.last_tx = tx;
        self.last_at = Some(now);
        self.current.clone()
    }
}

/// Форматирует скорость: до 1 МБ/с показывает КБ/с, дальше МБ/с.
pub fn format_rate(bytes_per_second: f64) -> String {
    let value = bytes_per_second.max(0.0);
    let kb = value / 1024.0;
    let mb = kb / 1024.0;
    if mb >= 10.0 {
        format!("{mb:.0} МБ/с")
    } else if mb >= 1.0 {
        format!("{mb:.1} МБ/с")
    } else if kb >= 10.0 {
        format!("{kb:.0} КБ/с")
    } else {
        format!("{kb:.1} КБ/с")
    }
}

fn ceiling_bps(peak: f64) -> f64 {
    const STEPS_MB: [f64; 8] = [0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 25.0, 50.0];
    let peak_mb = peak.max(0.0) / (1024.0 * 1024.0);
    for step in STEPS_MB {
        if peak_mb < step {
            return step * 1024.0 * 1024.0;
        }
    }
    100.0 * 1024.0 * 1024.0
}

fn read_counters() -> Option<(u64, u64)> {
    #[cfg(windows)]
    {
        read_counters_windows()
    }
    #[cfg(not(windows))]
    {
        read_counters_linux()
    }
}

#[cfg(windows)]
fn read_counters_windows() -> Option<(u64, u64)> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
    use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;

    const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
    const IF_TYPE_TUNNEL: u32 = 131;

    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table) != 0 || table.is_null() {
            return None;
        }
        let entries = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), entries);
        let mut rx = 0u64;
        let mut tx = 0u64;
        for row in rows {
            if row.OperStatus != IfOperStatusUp {
                continue;
            }
            if row.Type == IF_TYPE_SOFTWARE_LOOPBACK || row.Type == IF_TYPE_TUNNEL {
                continue;
            }
            rx = rx.saturating_add(row.InOctets);
            tx = tx.saturating_add(row.OutOctets);
        }
        FreeMibTable(table.cast());
        Some((rx, tx))
    }
}

#[cfg(not(windows))]
fn read_counters_linux() -> Option<(u64, u64)> {
    let text = std::fs::read_to_string("/proc/net/dev").ok()?;
    let mut rx = 0u64;
    let mut tx = 0u64;
    for line in text.lines().skip(2) {
        let Some((name, rest)) = line.split_once(':') else {
            continue;
        };
        let iface = name.trim();
        if iface == "lo" || iface.starts_with("tun") || iface.starts_with("wg") {
            continue;
        }
        let cols: Vec<&str> = rest.split_whitespace().collect();
        if cols.len() < 9 {
            continue;
        }
        rx = rx.saturating_add(cols[0].parse().unwrap_or(0));
        tx = tx.saturating_add(cols[8].parse().unwrap_or(0));
    }
    Some((rx, tx))
}

#[cfg(test)]
mod tests {
    use super::{ceiling_bps, format_rate};

    #[test]
    fn formats_kilobytes_and_megabytes() {
        assert_eq!(format_rate(512.0), "0.5 КБ/с");
        assert_eq!(format_rate(20.0 * 1024.0), "20 КБ/с");
        assert_eq!(format_rate(1.5 * 1024.0 * 1024.0), "1.5 МБ/с");
        assert_eq!(format_rate(12.0 * 1024.0 * 1024.0), "12 МБ/с");
    }

    #[test]
    fn ceiling_steps_up_with_peak() {
        assert!(ceiling_bps(100.0 * 1024.0) < ceiling_bps(3.0 * 1024.0 * 1024.0));
    }
}
