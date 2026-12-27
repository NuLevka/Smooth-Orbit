//! Fetching documents, and new versions of the program.
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Result<Handle> {
        if p.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Handle(p))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

const LIMIT: usize = 8 << 20;

pub fn get(url: &str) -> Result<String> {
    fetch(url, LIMIT, |_| {}).map(|b| String::from_utf8_lossy(&b).into_owned())
}
/// The server has answered that there is no such thing.
pub fn missing(e: &Error) -> bool {
    e.code() == status(404)
}
fn status(code: u32) -> HRESULT {
    HRESULT(0x8019_0000u32 as i32 | code as i32)
}

/// Not more than about `limit` bytes. `so_far` hears how many there are.
pub fn fetch(url: &str, limit: usize, so_far: impl FnMut(usize)) -> Result<Vec<u8>> {
    let (_, _, body) = fetch_headers(url, &[], true, limit, so_far)?;
    Ok(body)
}

/// Fetch over HTTPS with custom request headers and optional redirect following.
/// Returns `(status_code, location_header, body)`.
pub fn fetch_headers(
    url: &str,
    headers: &[(&str, &str)],
    follow_redirects: bool,
    limit: usize,
    mut so_far: impl FnMut(usize),
) -> Result<(u32, Option<String>, Vec<u8>)> {
    unsafe {
        let wide: Vec<u16> = url.encode_utf16().collect();
        let mut u = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, dwHostNameLength: u32::MAX, dwUrlPathLength: u32::MAX, ..Default::default() };
        WinHttpCrackUrl(&wide, 0, &mut u)?;
        // Nothing the shell fetches has a reason to travel unencrypted.
        if u.nScheme != WINHTTP_INTERNET_SCHEME_HTTPS {
            return Err(E_INVALIDARG.into());
        }
        let host = HSTRING::from_wide(std::slice::from_raw_parts(u.lpszHostName.0, u.dwHostNameLength as usize));
        let path = HSTRING::from_wide(std::slice::from_raw_parts(u.lpszUrlPath.0, wide.as_ptr_range().end.offset_from(u.lpszUrlPath.0) as usize));
        let agent = HSTRING::from("SmoothOrbit/1.0");
        let s = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        let read_ms = if limit > LIMIT { 60_000 } else { 10_000 };
        WinHttpSetTimeouts(s.0, 5000, 5000, 10_000, read_ms)?;
        // No compression: with it, reading fails on some machines, and the documents are small.
        let c = Handle::new(WinHttpConnect(s.0, &host, u.nPort, 0))?;
        let r = Handle::new(WinHttpOpenRequest(c.0, w!("GET"), &path, None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        if !follow_redirects {
            let opt: u32 = WINHTTP_DISABLE_REDIRECTS;
            WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(std::slice::from_raw_parts(&opt as *const u32 as *const u8, size_of::<u32>())))?;
        }
        for (k, v) in headers {
            let line: Vec<u16> = format!("{k}: {v}\r\n").encode_utf16().collect();
            WinHttpAddRequestHeaders(r.0, &line, WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE)?;
        }
        WinHttpSendRequest(r.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        if matches!(code, 301 | 302 | 303 | 307 | 308) {
            let mut len = 0u32;
            let _ = WinHttpQueryHeaders(r.0, WINHTTP_QUERY_LOCATION, None, None, &mut len, std::ptr::null_mut());
            let loc = if len > 0 {
                let mut buf = vec![0u16; (len as usize / 2) + 1];
                if WinHttpQueryHeaders(r.0, WINHTTP_QUERY_LOCATION, None, Some(buf.as_mut_ptr() as _), &mut len, std::ptr::null_mut()).is_ok() {
                    let end = buf.iter().position(|ch| *ch == 0).unwrap_or(buf.len());
                    Some(String::from_utf16_lossy(&buf[..end]))
                } else {
                    None
                }
            } else {
                None
            };
            return Ok((code, loc, vec![]));
        }
        if code != 200 {
            return Err(Error::new(status(code), format!("HTTP {code}")));
        }
        let mut out = vec![];
        let mut b = [0u8; 16384];
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
            if n == 0 {
                break;
            }
            if out.len().saturating_add(n as usize) > limit {
                return Err(Error::new(E_INVALIDARG, "Response exceeds size limit"));
            }
            out.extend_from_slice(&b[..n as usize]);
            so_far(out.len());
        }
        Ok((code, None, out))
    }
}
