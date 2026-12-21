#![cfg(windows)]
use windows::core::w;
use windows::Win32::Graphics::DirectWrite::*;

fn main() {
    unsafe {
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap();
        for face in ["Segoe UI", "Cascadia Mono", "Cascadia Code"] {
            let wf: Vec<u16> = face.encode_utf16().chain(std::iter::once(0)).collect();
            for &size in &[7.0f32, 8.0, 9.0, 9.5, 10.0, 11.0, 12.0, 14.0, 16.0, 24.0] {
                for &weight in &[DWRITE_FONT_WEIGHT_REGULAR, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_FONT_WEIGHT_BOLD] {
                    let fmt = dw.CreateTextFormat(
                        windows::core::PCWSTR(wf.as_ptr()), None, weight,
                        DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("zh-cn")).unwrap();
                    let s: Vec<u16> = "Hg".encode_utf16().collect();
                    let layout = dw.CreateTextLayout(&s, &fmt, 4096.0, size * 3.0).unwrap();
                    let mut lm = [DWRITE_LINE_METRICS::default()];
                    let mut n = 0u32;
                    let _ = layout.GetLineMetrics(Some(&mut lm), &mut n);
                    let mut tm = DWRITE_TEXT_METRICS::default();
                    let _ = layout.GetMetrics(&mut tm);
                    println!("{:14} {:4} {:?} h={:.3} base={:.3} width={:.3}", face, size, weight, lm[0].height, lm[0].baseline, tm.width);
                }
            }
        }
    }
}
