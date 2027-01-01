//! Synchronous WinHTTP, called only from a worker. Use the user's proxy and Windows TLS.
use std::ffi::c_void;
use std::ptr;
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Source {
    Org,
    Com,
    GitHub,
}

impl Source {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Org => "gh-proxy.org",
            Self::Com => "gh-proxy.com",
            Self::GitHub => "GitHub",
        }
    }

    fn url(self, official: &str) -> Result<String, String> {
        if self == Self::GitHub {
            return Ok(official.into());
        }
        // Never send metadata queries, signed redirects or credentials to a mirror.
        if !official.starts_with(&format!("{}/v", super::DOWNLOAD)) {
            return Err("镜像仅用于下载本仓库的正式版附件。".into());
        }
        Ok(format!("https://{}/{official}", self.label()))
    }
}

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

fn destination(url: &str, source: Source) -> Result<(&str, String), String> {
    let (host, path) = url
        .strip_prefix("https://")
        .and_then(|s| s.split_once('/'))
        .ok_or("更新地址必须使用 HTTPS")?;
    let official = matches!(
        host,
        "api.github.com"
            | "github.com"
            | "release-assets.githubusercontent.com"
            | "objects.githubusercontent.com"
    );
    let mirror = source != Source::GitHub
        && (host == source.label() || host.ends_with(&format!(".{}", source.label())))
        && host.split('.').all(|part| {
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        });
    if !(official || mirror) || url.contains(['\\', '#']) || url.chars().any(char::is_control) {
        return Err("已拒绝不受信任的更新地址或跳转。".into());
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

fn request(
    session: &Handle,
    host: &str,
    path: &str,
    offset: usize,
) -> windows::core::Result<(Handle, Handle)> {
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
        let mut headers = String::from("Accept-Encoding: identity\r\n");
        if offset > 0 {
            headers.push_str(&format!("Range: bytes={offset}-\r\n"));
        }
        let wide: Vec<_> = headers.encode_utf16().collect();
        WinHttpSendRequest(req.0, Some(&wide), None, 0, 0, 0)?;
        WinHttpReceiveResponse(req.0, ptr::null_mut())?;
        Ok((connection, req))
    }
}

fn network_error(e: windows::core::Error) -> String {
    format!("更新连接失败，请检查网络或系统代理。{e}")
}

pub(super) fn get(url: &str, limit: usize) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    transfer(Source::GitHub, url, limit, &mut body, |_| {})?;
    Ok(body)
}

fn valid_range(range: &str, offset: usize, size: usize) -> bool {
    offset > 0 && offset < size && range == format!("bytes {offset}-{}/{size}", size - 1)
}

fn slow(elapsed: Duration, received: usize, total: usize, size: usize) -> bool {
    size >= 1024 * 1024
        && total < size / 2
        && elapsed >= Duration::from_secs(5)
        && (received as f64 / elapsed.as_secs_f64()) < 150.0 * 1024.0
}

pub(super) fn transfer(
    source: Source,
    url: &str,
    limit: usize,
    body: &mut Vec<u8>,
    progress: impl Fn(usize),
) -> Result<(), String> {
    let start = Instant::now();
    let mut url = source.url(url)?;
    let session = unsafe {
        let s = Handle::new(WinHttpOpen(
            w!("151500PX-Export"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))
        .map_err(network_error)?;
        let timeout = if source == Source::GitHub {
            15000
        } else {
            6000
        };
        WinHttpSetTimeouts(s.0, 5000, 6000, 6000, timeout).map_err(network_error)?;
        s
    };
    for _ in 0..5 {
        let (host, path) = destination(&url, source)?;
        let (_connection, req) =
            request(&session, host, &path, body.len()).map_err(network_error)?;
        let code = header(&req, WINHTTP_QUERY_STATUS_CODE).map_err(network_error)?;
        match code.as_str() {
            "200" => body.clear(), // A server can ignore Range and return the entire file.
            "206" => {
                let range = header(&req, WINHTTP_QUERY_CONTENT_RANGE).map_err(network_error)?;
                if !valid_range(&range, body.len(), limit) {
                    return Err("续传位置与发行文件大小不符。".into());
                }
            }
            "301" | "302" | "303" | "307" | "308" => {
                url = header(&req, WINHTTP_QUERY_LOCATION).map_err(network_error)?;
                continue;
            }
            _ => return Err(format!("{} 返回 HTTP {code}。", source.label())),
        }
        let mut sample = (start, body.len());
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
                return Ok(());
            }
            if body.len() + read as usize > limit {
                return Err("更新文件超过预期大小，已停止。".into());
            }
            body.extend_from_slice(&buf[..read as usize]);
            progress(body.len());
            if source != Source::GitHub && sample.0.elapsed() >= Duration::from_secs(5) {
                if slow(sample.0.elapsed(), body.len() - sample.1, body.len(), limit) {
                    return Err("镜像下载过慢。".into());
                }
                sample = (Instant::now(), body.len());
            }
        }
    }
    Err("更新下载跳转次数过多。".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirects_only_allow_github_https() {
        assert!(destination(
            "https://release-assets.githubusercontent.com/a?sig=abc%2F",
            Source::GitHub
        )
        .is_ok());
        for bad in [
            "http://github.com/a",
            "https://github.com.attacker.com/a",
            "https://github.com@other.org/a",
            "https://github.com:443/a",
            "https://example.org\\@github.com/a",
            "https://localhost/a",
        ] {
            for source in [Source::GitHub, Source::Org, Source::Com] {
                assert!(destination(bad, source).is_err(), "{bad}");
            }
        }
    }

    #[test]
    fn mirrors_are_scoped_to_the_current_asset_request() {
        assert!(Source::Org.url(super::super::API).is_err());
        assert!(destination("https://gh-proxy.org/a", Source::GitHub).is_err());
        assert!(destination("https://cdn.gh-proxy.org/a", Source::Org).is_ok());
        assert!(destination("https://gh-proxy.com/a", Source::Org).is_err());
        assert!(destination("https://gh-proxy.org.attacker.com/a", Source::Org).is_err());
        assert!(destination("https://user@cdn.gh-proxy.org/a", Source::Org).is_err());
    }

    #[test]
    fn resume_requires_the_exact_remaining_range() {
        assert!(valid_range("bytes 3-9/10", 3, 10));
        assert!(!valid_range("bytes 0-9/10", 0, 10));
        assert!(!valid_range("bytes 2-9/10", 3, 10));
        assert!(!valid_range("bytes 3-9/11", 3, 10));
    }

    #[test]
    fn slow_mirror_switch_only_applies_early_in_a_large_download() {
        let elapsed = Duration::from_secs(5);
        let size = 5 * 1024 * 1024;
        assert!(slow(elapsed, 1000, 1000, size));
        assert!(!slow(elapsed, 1000, size / 2, size));
        assert!(!slow(elapsed, 750 * 1024, 750 * 1024, size));
        assert!(!slow(Duration::from_secs(4), 1000, 1000, size));
    }
}
