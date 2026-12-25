use aeroway_core::bandwidth_scale::{ceiling_megabits, format, format_live, megabits_from_bytes};
use aeroway_core::flow_trace::FlowSample;
use aeroway_core::net_flow::NetSpeed;
use aeroway_core::wave_math::crest;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

const WINDOW_MS: i64 = 60_000;

/// Рисует волны и график скорости в пиксельный буфер Главной.
pub fn render_home_background(
    width: u32,
    height: u32,
    time_ms: f64,
    shown_flow: f64,
    running: bool,
    net: &NetSpeed,
) -> Image {
    let width = width.max(1);
    let height = height.max(1);
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(width, height);
    let pixels = buffer.make_mut_bytes();
    fill(pixels, width, height, Rgba8Pixel { r: 5, g: 11, b: 27, a: 255 });

    let speed = if running { 1.05 } else { 0.07 };
    let amplitude = if running { crest(shown_flow, time_ms, true) } else { 3.0 };
    let alpha = if running { 34 } else { 10 };
    let t = time_ms / 1000.0 * speed;
    for wave in 0..4 {
        draw_wave(pixels, width, height, wave, t, amplitude, alpha);
    }
    draw_rate_chart(pixels, width, height, net);
    Image::from_rgba8(buffer)
}

fn fill(pixels: &mut [u8], width: u32, height: u32, color: Rgba8Pixel) {
    for y in 0..height {
        for x in 0..width {
            put(pixels, width, x, y, color);
        }
    }
}

fn draw_wave(pixels: &mut [u8], width: u32, height: u32, wave: i32, t: f64, amplitude: f64, alpha: u8) {
    for x in 0..width {
        let y = height as f64 * (0.48 + wave as f64 * 0.09)
            + (x as f64 * 0.011 + t * 1.15 + wave as f64 * 0.7).sin() * amplitude * (0.55 + wave as f64 * 0.18);
        let start = y.max(0.0).min(height as f64 - 1.0) as u32;
        for py in start..height {
            blend(pixels, width, x, py, alpha);
        }
    }
}

fn draw_rate_chart(pixels: &mut [u8], width: u32, height: u32, net: &NetSpeed) {
    if width < 160 || height < 80 {
        return;
    }
    let band = (height as f64 * 0.1).clamp(54.0, 78.0);
    let plot_left = 10.0;
    let plot_right = width as f64 - 78.0;
    let plot_bottom = height as f64 - 18.0;
    let plot_top = height as f64 - band + 6.0;
    if plot_right - plot_left < 40.0 || plot_bottom - plot_top < 16.0 {
        return;
    }

    let mut peak = 0.0f64;
    let mut current = 0.0f64;
    for sample in &net.samples {
        let age = net.now_ms - sample.tick_ms;
        if !(0..=WINDOW_MS).contains(&age) {
            continue;
        }
        current = sample.bytes_per_second;
        peak = peak.max(sample.bytes_per_second);
    }
    let ceiling = ceiling_megabits(megabits_from_bytes(peak));
    let ceiling_bytes = ceiling * 1_000_000.0 / 8.0;
    let _ = (format(ceiling), format_live(megabits_from_bytes(current)));

    hline(pixels, width, plot_left, plot_right, plot_top);
    hline(pixels, width, plot_left, plot_right, plot_bottom);

    let points = chart_points(&net.samples, net.now_ms, plot_left, plot_right, plot_top, plot_bottom, ceiling_bytes);
    if points.len() < 2 {
        return;
    }
    for pair in points.windows(2) {
        fill_under(pixels, width, height, pair[0], pair[1], plot_bottom);
        stroke_line(pixels, width, height, pair[0], pair[1]);
    }
}

fn chart_points(
    samples: &[FlowSample],
    now_ms: i64,
    plot_left: f64,
    plot_right: f64,
    plot_top: f64,
    plot_bottom: f64,
    ceiling_bytes: f64,
) -> Vec<(f64, f64)> {
    let mut points = Vec::new();
    if ceiling_bytes <= 0.0 {
        return points;
    }
    for sample in samples {
        let age = now_ms - sample.tick_ms;
        if !(0..=WINDOW_MS).contains(&age) {
            continue;
        }
        let x = plot_right - age as f64 / WINDOW_MS as f64 * (plot_right - plot_left);
        let unit = (sample.bytes_per_second / ceiling_bytes).clamp(0.0, 1.0);
        let y = plot_bottom - unit * (plot_bottom - plot_top);
        points.push((x, y));
    }
    points
}

fn fill_under(pixels: &mut [u8], width: u32, height: u32, a: (f64, f64), b: (f64, f64), bottom: f64) {
    let x0 = a.0.min(b.0).floor() as i32;
    let x1 = a.0.max(b.0).ceil() as i32;
    for x in x0..=x1 {
        if x < 0 || x >= width as i32 {
            continue;
        }
        let t = if (b.0 - a.0).abs() < 0.001 { 0.0 } else { (x as f64 - a.0) / (b.0 - a.0) };
        let y = a.1 + (b.1 - a.1) * t;
        let start = y.max(0.0) as i32;
        let end = bottom.min(height as f64 - 1.0) as i32;
        for py in start..=end {
            blend(pixels, width, x as u32, py as u32, 38);
        }
    }
}

fn stroke_line(pixels: &mut [u8], width: u32, height: u32, a: (f64, f64), b: (f64, f64)) {
    let steps = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) as i32).max(1);
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let x = a.0 + (b.0 - a.0) * t;
        let y = a.1 + (b.1 - a.1) * t;
        for dx in -1..=1 {
            for dy in -1..=0 {
                let px = x as i32 + dx;
                let py = y as i32 + dy;
                if px >= 0 && py >= 0 && px < width as i32 && py < height as i32 {
                    blend(pixels, width, px as u32, py as u32, 204);
                }
            }
        }
    }
}

fn hline(pixels: &mut [u8], width: u32, x0: f64, x1: f64, y: f64) {
    let y = y.round() as i32;
    if y < 0 {
        return;
    }
    for x in x0.round() as i32..=x1.round() as i32 {
        if x >= 0 && x < width as i32 {
            blend_rgb(pixels, width, x as u32, y as u32, (201, 184, 150, 42));
        }
    }
}

fn put(pixels: &mut [u8], width: u32, x: u32, y: u32, color: Rgba8Pixel) {
    let i = ((y * width + x) * 4) as usize;
    pixels[i] = color.r;
    pixels[i + 1] = color.g;
    pixels[i + 2] = color.b;
    pixels[i + 3] = color.a;
}

fn blend(pixels: &mut [u8], width: u32, x: u32, y: u32, a: u8) {
    blend_rgb(pixels, width, x, y, (224, 178, 64, a));
}

fn blend_rgb(pixels: &mut [u8], width: u32, x: u32, y: u32, color: (u8, u8, u8, u8)) {
    let (r, g, b, a) = color;
    let i = ((y * width + x) * 4) as usize;
    let alpha = a as f32 / 255.0;
    pixels[i] = (r as f32 * alpha + pixels[i] as f32 * (1.0 - alpha)) as u8;
    pixels[i + 1] = (g as f32 * alpha + pixels[i + 1] as f32 * (1.0 - alpha)) as u8;
    pixels[i + 2] = (b as f32 * alpha + pixels[i + 2] as f32 * (1.0 - alpha)) as u8;
    pixels[i + 3] = 255;
}
