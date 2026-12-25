use serde::{Deserialize, Serialize};

/// Одна точка минутной истории скорости.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct FlowSample {
    pub tick_ms: i64,
    pub bytes_per_second: f64,
}

/// Кольцевой буфер последней минуты скорости.
#[derive(Debug, Clone)]
pub struct FlowTrace {
    buffer: [FlowSample; Self::CAPACITY],
    count: usize,
    next: usize,
}

impl Default for FlowTrace {
    fn default() -> Self {
        Self {
            buffer: [FlowSample::default(); Self::CAPACITY],
            count: 0,
            next: 0,
        }
    }
}

impl FlowTrace {
    pub const CAPACITY: usize = 256;
    pub const WINDOW_MS: i64 = 60_000;

    /// Добавляет новую точку скорости.
    pub fn push(&mut self, tick_ms: i64, bytes_per_second: f64) {
        self.buffer[self.next] = FlowSample {
            tick_ms,
            bytes_per_second: bytes_per_second.max(0.0),
        };
        self.next = (self.next + 1) % Self::CAPACITY;
        if self.count < Self::CAPACITY {
            self.count += 1;
        }
    }

    /// Возвращает точки от старых к новым.
    pub fn samples(&self) -> Vec<FlowSample> {
        let mut out = Vec::with_capacity(self.count);
        let start = (self.next + Self::CAPACITY - self.count) % Self::CAPACITY;
        for i in 0..self.count {
            out.push(self.buffer[(start + i) % Self::CAPACITY]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::FlowTrace;

    #[test]
    fn ring_keeps_latest_points_in_order() {
        let mut trace = FlowTrace::default();
        for i in 0..300 {
            trace.push(i, i as f64);
        }
        let samples = trace.samples();
        assert_eq!(samples.len(), FlowTrace::CAPACITY);
        assert_eq!(samples[0].tick_ms, 44);
        assert_eq!(samples[samples.len() - 1].tick_ms, 299);
        assert_eq!(FlowTrace::WINDOW_MS, 60_000);
    }
}
