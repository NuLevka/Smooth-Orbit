//! Native Windows OCR (Windows.Media.Ocr) with an interactive screen-region capture overlay.
use std::cell::RefCell;
use windows::core::PCWSTR;
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Recognize text inside a tightly packed BGRA8 pixel buffer using Windows.Media.Ocr.
pub fn recognize_bgra(bgra: &[u8], width: u32, height: u32) -> Result<String, String> {
    if width < 2 || height < 2 || bgra.len() < (width as usize).saturating_mul(height as usize).saturating_mul(4) {
        return Err("Region too small".into());
    }
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .ok()
        .or_else(|| Language::CreateLanguage(&windows::core::HSTRING::from("ru")).ok().and_then(|l| OcrEngine::TryCreateFromLanguage(&l).ok()))
        .or_else(|| Language::CreateLanguage(&windows::core::HSTRING::from("en-US")).ok().and_then(|l| OcrEngine::TryCreateFromLanguage(&l).ok()))
        .ok_or_else(|| "Windows OCR language pack unavailable".to_string())?;

    let max_dim = OcrEngine::MaxImageDimension().unwrap_or(10_000).max(64);
    if width > max_dim || height > max_dim {
        return Err("Region too large for OCR".into());
    }

    let writer = DataWriter::new().map_err(|e| e.to_string())?;
    writer.WriteBytes(bgra).map_err(|e| e.to_string())?;
    let buffer = writer.DetachBuffer().map_err(|e| e.to_string())?;
    let bmp = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        width as i32,
        height as i32,
        BitmapAlphaMode::Premultiplied,
    )
    .map_err(|e| e.to_string())?;

    let result = engine.RecognizeAsync(&bmp).map_err(|e| e.to_string())?.join().map_err(|e| e.to_string())?;
    let lines = result.Lines().map_err(|e| e.to_string())?;
    let count = lines.Size().map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        if let Ok(line) = lines.GetAt(i) {
            if let Ok(txt) = line.Text() {
                let s = txt.to_string();
                if !s.trim().is_empty() {
                    out.push(s);
                }
            }
        }
    }
    Ok(out.join("\r\n").trim().to_string())
}

struct CaptureState {
    w: i32,
    h: i32,
    bright: Vec<u8>,
    dimmed: Vec<u8>,
    accent_bgr: u32,
    dragging: bool,
    start: (i32, i32),
    cur: (i32, i32),
    done: Option<Option<(i32, i32, i32, i32)>>,
}

thread_local! {
    static CAP: RefCell<Option<CaptureState>> = const { RefCell::new(None) };
}

fn rgb_to_bgr(rgb: u32) -> u32 {
    let r = (rgb >> 16) & 0xff;
    let g = (rgb >> 8) & 0xff;
    let b = rgb & 0xff;
    (b << 16) | (g << 8) | r
}

fn selection_rect(s: &CaptureState) -> Option<(i32, i32, i32, i32)> {
    let x0 = s.start.0.min(s.cur.0).clamp(0, s.w);
    let y0 = s.start.1.min(s.cur.1).clamp(0, s.h);
    let x1 = s.start.0.max(s.cur.0).clamp(0, s.w);
    let y1 = s.start.1.max(s.cur.1).clamp(0, s.h);
    if x1 - x0 >= 6 && y1 - y0 >= 6 {
        Some((x0, y0, x1, y1))
    } else {
        None
    }
}

unsafe fn paint_overlay(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    CAP.with_borrow(|slot| {
        let Some(s) = slot else { return };
        let mem_dc = CreateCompatibleDC(Some(hdc));
        let bmp = CreateCompatibleBitmap(hdc, s.w, s.h);
        let old_bmp = SelectObject(mem_dc, bmp.into());

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: s.w,
                biHeight: -s.h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        // Draw dimmed background.
        let _ = SetDIBitsToDevice(
            mem_dc,
            0,
            0,
            s.w as u32,
            s.h as u32,
            0,
            0,
            0,
            s.h as u32,
            s.dimmed.as_ptr().cast(),
            &bmi,
            DIB_RGB_COLORS,
        );

        // Reveal bright pixels inside selection + crisp accent border.
        if let Some((x0, y0, x1, y1)) = selection_rect(s) {
            let sw = x1 - x0;
            let sh = y1 - y0;
            let _ = StretchDIBits(
                mem_dc,
                x0,
                y0,
                sw,
                sh,
                x0,
                y0,
                sw,
                sh,
                Some(s.bright.as_ptr().cast()),
                &bmi,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            let pen = CreatePen(PS_SOLID, 2, COLORREF(s.accent_bgr));
            let null_brush = GetStockObject(HOLLOW_BRUSH);
            let old_pen = SelectObject(mem_dc, pen.into());
            let old_brush = SelectObject(mem_dc, null_brush);
            let _ = Rectangle(mem_dc, x0, y0, x1, y1);
            SelectObject(mem_dc, old_pen);
            SelectObject(mem_dc, old_brush);
            let _ = DeleteObject(pen.into());
        }

        // Top hint pill.
        let hint = if crate::util::system_look().russian {
            "Выдели область с текстом · Esc — отмена"
        } else {
            "Drag to capture text · Esc to cancel"
        };
        let wide: Vec<u16> = hint.encode_utf16().collect();
        let pill_w = 340;
        let pill_h = 34;
        let px = (s.w - pill_w) / 2;
        let py = 24;
        let brush = CreateSolidBrush(COLORREF(0x00242020));
        let border = CreatePen(PS_SOLID, 1, COLORREF(s.accent_bgr));
        let old_b = SelectObject(mem_dc, brush.into());
        let old_p = SelectObject(mem_dc, border.into());
        let _ = RoundRect(mem_dc, px, py, px + pill_w, py + pill_h, 17, 17);
        SelectObject(mem_dc, old_b);
        SelectObject(mem_dc, old_p);
        let _ = DeleteObject(brush.into());
        let _ = DeleteObject(border.into());

        let font = CreateFontW(
            -15,
            0,
            0,
            0,
            600,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            DEFAULT_PITCH.0 as u32,
            windows::core::w!("Segoe UI"),
        );
        let old_f = SelectObject(mem_dc, font.into());
        let _ = SetBkMode(mem_dc, TRANSPARENT);
        let _ = SetTextColor(mem_dc, COLORREF(0x00F6F5F8));
        let mut tr = RECT { left: px, top: py, right: px + pill_w, bottom: py + pill_h };
        let mut mutable_wide = wide;
        let _ = DrawTextW(mem_dc, &mut mutable_wide, &mut tr, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SelectObject(mem_dc, old_f);
        let _ = DeleteObject(font.into());

        let _ = BitBlt(hdc, 0, 0, s.w, s.h, Some(mem_dc), 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem_dc);
    });
    let _ = EndPaint(hwnd, &ps);
}

unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint_overlay(hwnd);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_SETCURSOR => {
            if let Ok(cur) = LoadCursorW(None, IDC_CROSS) {
                SetCursor(Some(cur));
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, w, l)
        }
        WM_KEYDOWN => {
            if w.0 as u16 == VK_ESCAPE.0 {
                CAP.with_borrow_mut(|slot| {
                    if let Some(s) = slot {
                        s.done = Some(None);
                    }
                });
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            CAP.with_borrow_mut(|slot| {
                if let Some(s) = slot {
                    s.done = Some(None);
                }
            });
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (l.0 & 0xffff) as i16 as i32;
            let y = ((l.0 >> 16) & 0xffff) as i16 as i32;
            CAP.with_borrow_mut(|slot| {
                if let Some(s) = slot {
                    s.dragging = true;
                    s.start = (x, y);
                    s.cur = (x, y);
                }
            });
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (l.0 & 0xffff) as i16 as i32;
            let y = ((l.0 >> 16) & 0xffff) as i16 as i32;
            let mut need_paint = false;
            CAP.with_borrow_mut(|slot| {
                if let Some(s) = slot {
                    if s.dragging {
                        s.cur = (x, y);
                        need_paint = true;
                    }
                }
            });
            if need_paint {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = (l.0 & 0xffff) as i16 as i32;
            let y = ((l.0 >> 16) & 0xffff) as i16 as i32;
            CAP.with_borrow_mut(|slot| {
                if let Some(s) = slot {
                    if s.dragging {
                        s.cur = (x, y);
                        s.dragging = false;
                        s.done = Some(selection_rect(s));
                    }
                }
            });
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

/// Show a fullscreen region-capture overlay, crop the chosen rectangle, and run Windows OCR.
pub fn capture_region_and_ocr(accent_rgb: u32) -> Result<Option<String>, String> {
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if vw <= 0 || vh <= 0 {
            return Err("Invalid virtual screen bounds".into());
        }

        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: vw,
                biHeight: -vh,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let dib = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).map_err(|e| e.to_string())?;
        let old = SelectObject(mem_dc, dib.into());
        let ok = BitBlt(mem_dc, 0, 0, vw, vh, Some(screen_dc), vx, vy, SRCCOPY | CAPTUREBLT).is_ok();
        let byte_len = (vw as usize) * (vh as usize) * 4;
        let bright = if ok && !bits.is_null() {
            let mut v = std::slice::from_raw_parts(bits as *const u8, byte_len).to_vec();
            for px in v.as_chunks_mut::<4>().0 {
                px[3] = 255;
            }
            v
        } else {
            Vec::new()
        };
        SelectObject(mem_dc, old);
        let _ = DeleteObject(dib.into());
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);
        if bright.is_empty() {
            return Err("Screen capture failed".into());
        }

        let mut dimmed = bright.clone();
        for px in dimmed.as_chunks_mut::<4>().0 {
            px[0] = ((px[0] as u16 * 140) / 255) as u8;
            px[1] = ((px[1] as u16 * 140) / 255) as u8;
            px[2] = ((px[2] as u16 * 140) / 255) as u8;
            px[3] = 255;
        }

        CAP.set(Some(CaptureState {
            w: vw,
            h: vh,
            bright,
            dimmed,
            accent_bgr: rgb_to_bgr(accent_rgb),
            dragging: false,
            start: (0, 0),
            cur: (0, 0),
            done: None,
        }));

        let hi: HINSTANCE = GetModuleHandleW(None).map_err(|e| e.to_string())?.into();
        let class_name: PCWSTR = windows::core::w!("SmoothOrbit.OcrOverlay");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(overlay_proc),
            hInstance: hi,
            hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name,
            windows::core::w!("Smooth Orbit OCR"),
            WS_POPUP | WS_VISIBLE,
            vx,
            vy,
            vw,
            vh,
            None,
            None,
            Some(hi),
            None,
        )
        .map_err(|e| e.to_string())?;
        let _ = SetForegroundWindow(hwnd);
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(hwnd));

        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        let _ = DestroyWindow(hwnd);

        let state = CAP.take();
        let Some(state) = state else { return Ok(None) };
        let Some(Some((x0, y0, x1, y1))) = state.done else { return Ok(None) };
        let cw = (x1 - x0) as u32;
        let ch = (y1 - y0) as u32;
        let stride = (state.w as usize) * 4;
        let mut crop = Vec::with_capacity((cw as usize) * (ch as usize) * 4);
        for row in y0..y1 {
            let start = (row as usize) * stride + (x0 as usize) * 4;
            let end = start + (cw as usize) * 4;
            crop.extend_from_slice(&state.bright[start..end]);
        }
        drop(state);
        let text = recognize_bgra(&crop, cw, ch)?;
        Ok(Some(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ocr_rejects_tiny_buffers_safely() {
        assert!(recognize_bgra(&[], 0, 0).is_err());
        assert!(recognize_bgra(&[0u8; 4], 1, 1).is_err());
    }

    #[test]
    fn ocr_engine_check_does_not_panic() {
        let blank = vec![255u8; 64 * 32 * 4];
        let _ = recognize_bgra(&blank, 64, 32);
    }
}
