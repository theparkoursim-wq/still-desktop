//! Turning what Windows draws, icons and letters that Still doesn't have, into Still's own pictures.

use still_core::{Mask, Picture};
use windows::{
    Win32::{
        Foundation::{COLORREF, SIZE},
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::{DI_MASK, DI_NORMAL, DrawIconEx, HICON},
    },
    core::w,
};

pub fn sheet(w: i32, h: i32) -> BITMAPINFO {
    BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() }
}

/// Lets GDI draw on an empty sheet and gives back its pixels.
fn drawn(w: i32, h: i32, draw: impl FnOnce(HDC)) -> Option<Vec<u32>> {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let made = CreateDIBSection(Some(dc), &sheet(w, h), DIB_RGB_COLORS, &mut bits, None, 0);
        let mut pixels = None;
        if let Ok(b) = made {
            if !bits.is_null() {
                let old = SelectObject(dc, b.into());
                draw(dc);
                let _ = GdiFlush();
                pixels = Some(std::slice::from_raw_parts(bits.cast::<u32>(), (w * h) as usize).to_vec());
                SelectObject(dc, old);
            }
            let _ = DeleteObject(b.into());
        }
        let _ = DeleteDC(dc);
        pixels
    }
}

pub fn icon(icon: HICON, side: i32) -> Option<Picture> {
    let paint = |how| drawn(side, side, |dc| unsafe { drop(DrawIconEx(dc, 0, 0, icon, side, side, 0, None, how)) });
    let mut pixels = paint(DI_NORMAL)?;
    if pixels.iter().all(|p| p >> 24 == 0) {
        // An old icon: it has a mask, white where nothing is drawn, and no alpha.
        for (p, m) in pixels.iter_mut().zip(paint(DI_MASK)?) {
            *p = if m & 0xFF_FFFF == 0 { *p | 0xFF00_0000 } else { 0 };
        }
    }
    tidy(side, side, pixels)
}

/// Takes the bitmap and frees it.
pub fn bitmap(b: HBITMAP) -> Option<Picture> {
    unsafe {
        let mut about = BITMAP::default();
        let got = GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some((&raw mut about).cast()));
        let (w, h) = (about.bmWidth, about.bmHeight);
        let mut picture = None;
        if got != 0 && (1..=512).contains(&w) && (1..=512).contains(&h) {
            let mut pixels = vec![0u32; (w * h) as usize];
            let dc = CreateCompatibleDC(None);
            if GetDIBits(dc, b, 0, h as u32, Some(pixels.as_mut_ptr().cast()), &mut sheet(w, h), DIB_RGB_COLORS) == h {
                picture = tidy(w, h, pixels);
            }
            let _ = DeleteDC(dc);
        }
        let _ = DeleteObject(b.into());
        picture
    }
}

/// Colours are never above their alpha, or adding them to what is below would spill over.
fn tidy(w: i32, h: i32, mut pixels: Vec<u32>) -> Option<Picture> {
    for p in &mut pixels {
        let a = *p >> 24;
        let c = |shift: u32| (*p >> shift & 0xFF).min(a) << shift;
        *p = a << 24 | c(16) | c(8) | c(0);
    }
    pixels.iter().any(|&p| p != 0).then_some(Picture { w, h, pixels })
}

pub fn words(text: &str, size: f32, bold: bool) -> Option<Mask> {
    let text: Vec<u16> = text.encode_utf16().take(200).collect();
    unsafe {
        let weight = if bold { 600 } else { 400 };
        let font = CreateFontW(-(size.round() as i32), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe UI"));
        let screen = CreateCompatibleDC(None);
        let old = SelectObject(screen, font.into());
        let (mut long, mut about) = (SIZE::default(), TEXTMETRICW::default());
        let known = GetTextExtentPoint32W(screen, &text, &mut long).as_bool() && GetTextMetricsW(screen, &mut about).as_bool();
        SelectObject(screen, old);
        let _ = DeleteDC(screen);
        let (w, h) = (long.cx.min(2000), long.cy.min(200));
        let mask = (known && w > 0 && h > 0).then(|| {
            drawn(w, h, |dc| {
                let old = SelectObject(dc, font.into());
                SetTextColor(dc, COLORREF(0xFF_FFFF));
                SetBkMode(dc, TRANSPARENT);
                let _ = TextOutW(dc, 0, 0, &text);
                SelectObject(dc, old);
            })
        });
        let _ = DeleteObject(font.into());
        Some(Mask { x: 0, y: -about.tmAscent, w, h, cover: mask??.into_iter().map(|p| p as u8).collect() })
    }
}
