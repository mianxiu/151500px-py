//! Synchronous WinHTTP, called only from a worker. Use the user's proxy and Windows TLS.
use std::ffi::c_void;
use std::ptr;
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> windows::core::Result<Self> {
        if raw.is_null() {
            Err(windows::core::Error::from_win32())
        } else {
            Ok(Self(raw))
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

fn destination(url: &str) -> Result<(&str, String), String> {
    let (host, path) = url
        .strip_prefix("https://")
        .and_then(|s| s.split_once('/'))
        .ok_or("更新地址必须使用 HTTPS")?;
    if !matches!(
        host,
        "api.github.com"
            | "github.com"
            | "release-assets.githubusercontent.com"
            | "objects.githubusercontent.com"
    ) || url.contains(['\\', '#'])
        || url.chars().any(char::is_control)
    {
        return Err("已拒绝非 GitHub 的更新地址或异常跳转".into());
    }
    Ok((host, format!("/{path}")))
}

fn header(request: &Handle, key: u32) -> windows::core::Result<String> {
    let mut buf = vec![0_u16; 8192];
    let mut len = (buf.len() * 2) as u32;
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            key,
            PCWSTR::null(),
            Some(buf.as_mut_ptr().cast()),
            &mut len,
            ptr::null_mut(),
        )?;
    }
    Ok(String::from_utf16_lossy(&buf[..len as usize / 2]))
}

fn request(session: &Handle, host: &str, path: &str) -> windows::core::Result<(Handle, Handle)> {
    unsafe {
        let connection = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), 443, 0))?;
        let req = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            &HSTRING::from(path),
            PCWSTR::null(),
            PCWSTR::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE | WINHTTP_FLAG_REFRESH,
        ))?;
        WinHttpSetOption(
            Some(req.0),
            WINHTTP_OPTION_DISABLE_FEATURE,
            Some(&(WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES).to_ne_bytes()),
        )?;
        WinHttpSendRequest(req.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(req.0, ptr::null_mut())?;
        Ok((connection, req))
    }
}

fn network_error(e: windows::core::Error) -> String {
    format!("无法连接 GitHub，请检查网络或系统代理。{e}")
}

pub(super) fn get(url: &str, limit: usize, progress: impl Fn(usize)) -> Result<Vec<u8>, String> {
    let start = Instant::now();
    let mut url = url.to_owned();
    let session = unsafe {
        let s = Handle::new(WinHttpOpen(
            w!("151500PX-Export"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))
        .map_err(network_error)?;
        WinHttpSetTimeouts(s.0, 5000, 8000, 8000, 15000).map_err(network_error)?;
        s
    };
    for _ in 0..5 {
        let (host, path) = destination(&url)?;
        let (_connection, req) = request(&session, host, &path).map_err(network_error)?;
        let code = header(&req, WINHTTP_QUERY_STATUS_CODE).map_err(network_error)?;
        match code.as_str() {
            "200" => (),
            "301" | "302" | "303" | "307" | "308" => {
                url = header(&req, WINHTTP_QUERY_LOCATION).map_err(network_error)?;
                continue;
            }
            _ => return Err(format!("GitHub 返回 HTTP {code}，请稍后重试。")),
        }
        let mut body = Vec::new();
        let mut buf = [0_u8; 32768];
        loop {
            if start.elapsed() > Duration::from_secs(180) {
                return Err("下载超时，请重试。".into());
            }
            let mut read = 0;
            unsafe {
                WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut read)
                    .map_err(network_error)?;
            }
            if read == 0 {
                return Ok(body);
            }
            if body.len() + read as usize > limit {
                return Err("GitHub 返回的文件超过预期大小，已停止。".into());
            }
            body.extend_from_slice(&buf[..read as usize]);
            progress(body.len());
        }
    }
    Err("GitHub 的跳转次数过多。".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirects_only_allow_github_https() {
        assert!(destination("https://release-assets.githubusercontent.com/a?sig=abc%2F").is_ok());
        for bad in [
            "http://github.com/a",
            "https://github.com.attacker.com/a",
            "https://github.com@other.org/a",
            "https://github.com:443/a",
            "https://example.org\\@github.com/a",
            "https://localhost/a",
        ] {
            assert!(destination(bad).is_err(), "{bad}");
        }
    }
}
