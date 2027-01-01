use crate::bandwidth_scale::{ceiling_megabits, format, format_live, megabits_from_bytes};
use crate::flow_trace::{FlowSample, FlowTrace};
use crate::wave_math::flow_from_bytes;
use serde::{Deserialize, Serialize};
use std::time::Instant;

/// Снимок скорости и минутной истории для графика на Главной.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetSpeed {
    pub bytes_per_second: f64,
    pub flow: f64,
    pub live_label: String,
    pub ceiling_label: String,
    pub now_ms: i64,
    pub samples: Vec<FlowSample>,
}

impl Default for NetSpeed {
    fn default() -> Self {
        Self {
            bytes_per_second: 0.0,
            flow: 0.0,
            live_label: format_live(0.0),
            ceiling_label: format(ceiling_megabits(0.0)),
            now_ms: 0,
            samples: Vec::new(),
        }
    }
}

/// Сэмплер скорости: обновляет счётчики примерно каждые 250 мс.
#[derive(Debug, Default)]
pub struct NetFlow {
    last_rx: u64,
    last_tx: u64,
    last_at: Option<Instant>,
    started_at: Option<Instant>,
    trace: FlowTrace,
    current: NetSpeed,
}

impl NetFlow {
    pub fn snapshot(&mut self) -> NetSpeed {
        let now = Instant::now();
        let started = *self.started_at.get_or_insert(now);
        let due = self
            .last_at
            .map(|prev| now.duration_since(prev).as_secs_f64() >= 0.25)
            .unwrap_or(true);
        if due {
            self.sample(now, started);
        } else {
            self.current.now_ms = started.elapsed().as_millis() as i64;
            self.current.samples = self.trace.samples();
        }
        self.current.clone()
    }

    fn sample(&mut self, now: Instant, started: Instant) {
        let tick_ms = started.elapsed().as_millis() as i64;
        let Some((rx, tx)) = read_counters() else {
            self.last_at = Some(now);
            self.current.now_ms = tick_ms;
            return;
        };

        if let Some(prev) = self.last_at {
            let seconds = now.duration_since(prev).as_secs_f64();
            if seconds >= 0.05 {
                let rx_delta = rx.saturating_sub(self.last_rx) as f64;
                let tx_delta = tx.saturating_sub(self.last_tx) as f64;
                let per_second = (rx_delta + tx_delta) / seconds;
                self.trace.push(tick_ms, per_second);
                let samples = self.trace.samples();
                let peak = samples
                    .iter()
                    .filter(|sample| tick_ms - sample.tick_ms <= FlowTrace::WINDOW_MS)
                    .map(|sample| sample.bytes_per_second)
                    .fold(0.0, f64::max);
                let megabits = megabits_from_bytes(per_second);
                self.current = NetSpeed {
                    bytes_per_second: per_second,
                    flow: flow_from_bytes(per_second),
                    live_label: format_live(megabits),
                    ceiling_label: format(ceiling_megabits(megabits_from_bytes(peak))),
                    now_ms: tick_ms,
                    samples,
                };
            }
        }

        self.last_rx = rx;
        self.last_tx = tx;
        self.last_at = Some(now);
    }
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
