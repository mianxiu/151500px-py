//! Official stable releases of the standalone exporter. Never load a repository or
//! an executable path from user settings, release notes or a command line.
mod http;
mod install;

use http::Source;
use serde::Deserialize;
use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};

pub use install::RunningApp;

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
pub const LATEST: &str = "https://github.com/mianxiu/151500px-py/releases/latest";
const API: &str = "https://api.github.com/repos/mianxiu/151500px-py/releases/latest";
const DOWNLOAD: &str = "https://github.com/mianxiu/151500px-py/releases/download";
const ASSET: &str = "1500px-export.exe";
const MAX_SIZE: usize = 64 * 1024 * 1024;
const SOURCES: [Source; 3] = [Source::Org, Source::Com, Source::GitHub];

#[derive(Clone, Copy)]
pub struct Progress {
    pub source: &'static str,
    pub bytes: usize,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Release {
    pub version: String,
    pub size: usize,
    sha256: String,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: usize,
    digest: Option<String>,
}

fn version(s: &str) -> Result<[u16; 3], String> {
    let fields: Vec<_> = s.split('.').collect();
    let mut numbers = [0; 3];
    if fields.len() != 3 {
        return Err("仅支持三段数字的正式版本。".into());
    }
    for (field, n) in fields.into_iter().zip(&mut numbers) {
        *n = field.parse().map_err(|_| "更新版本格式错误。")?;
        if n.to_string() != field {
            return Err("更新版本格式错误。".into());
        }
    }
    Ok(numbers)
}

fn sha256(bytes: &[u8]) -> Result<String, String> {
    let mut digest = [0_u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut digest).ok() }
        .map_err(|e| format!("SHA-256 校验失败。{e}"))?;
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

impl Release {
    fn from_api(data: &[u8]) -> Result<Self, String> {
        let info: GithubRelease =
            serde_json::from_slice(data).map_err(|_| "无法识别 GitHub 发行信息。")?;
        if info.draft || info.prerelease {
            return Err("已忽略草稿或预发布版本。".into());
        }
        let ver = info
            .tag_name
            .strip_prefix('v')
            .ok_or("发行标签缺少版本号。")?;
        version(ver)?;
        let url = format!("{DOWNLOAD}/{}/{ASSET}", info.tag_name);
        let exe = info
            .assets
            .iter()
            .find(|a| a.name == ASSET && a.browser_download_url == url)
            .ok_or("未找到本工具的正式版 EXE。")?;
        if !info.assets.iter().any(|a| {
            a.name == format!("{ASSET}.sha256") && a.browser_download_url == format!("{url}.sha256")
        }) {
            return Err("该版本缺少校验文件。".into());
        }
        let hash = exe
            .digest
            .as_deref()
            .and_then(|s| s.strip_prefix("sha256:"))
            .ok_or("GitHub 缺少 EXE 摘要。")?;
        Self {
            version: ver.into(),
            size: exe.size,
            sha256: hash.into(),
        }
        .validate()
    }

    fn validate(self) -> Result<Self, String> {
        version(&self.version)?;
        if !(1..=MAX_SIZE).contains(&self.size)
            || self.sha256.len() != 64
            || !self.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("发行文件大小或 SHA-256 格式错误。".into());
        }
        Ok(self)
    }

    pub fn newer(&self) -> bool {
        // Both versions have already been validated as stable x.y.z.
        version(&self.version).is_ok_and(|v| v > version(CURRENT).expect("Cargo version"))
    }

    fn verify(&self, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() != self.size || !bytes.starts_with(b"MZ") || sha256(bytes)? != self.sha256 {
            return Err("EXE 大小、格式或 SHA-256 不匹配，已停止更新。".into());
        }
        Ok(())
    }

    fn verify_checksum(&self, file: &[u8]) -> Result<(), String> {
        let text = std::str::from_utf8(file).map_err(|_| "校验文件编码错误。")?;
        if text.split_whitespace().ne([self.sha256.as_str(), ASSET]) {
            return Err("校验文件与 GitHub 发行信息不一致，已停止下载。".into());
        }
        Ok(())
    }

    fn checksum(&self, url: &str) -> Result<(), String> {
        let mut last_error = String::new();
        for source in SOURCES {
            let mut file = Vec::new();
            match http::transfer(source, url, 1024, &mut file, |_| {})
                .and_then(|_| self.verify_checksum(&file))
            {
                Ok(()) => return Ok(()),
                Err(e) => last_error = e,
            }
        }
        Err(format!("所有线路的校验文件均不可用。{last_error}"))
    }

    fn fetch_exe(
        &self,
        mut transfer: impl FnMut(Source, &mut Vec<u8>) -> Result<(), String>,
    ) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        let mut last_error = String::new();
        for source in SOURCES {
            let resuming = !bytes.is_empty();
            let result = transfer(source, &mut bytes);
            if result.is_ok() && bytes.len() == self.size {
                match self.verify(&bytes) {
                    Ok(()) => return Ok(bytes),
                    Err(e) => last_error = e,
                }
            } else {
                last_error = result.err().unwrap_or_else(|| "下载不完整。".into());
            }
            // A bad prefix from a mirror must not prevent a clean GitHub download.
            if source == Source::GitHub && resuming {
                bytes.clear();
                transfer(source, &mut bytes)?;
                self.verify(&bytes)?;
                return Ok(bytes);
            }
            if bytes.len() >= self.size || !bytes.starts_with(b"MZ") {
                bytes.clear();
            }
        }
        Err(format!("镜像和 GitHub 下载均未成功。{last_error}"))
    }

    pub fn download(&self, progress: impl Fn(Progress)) -> Result<Vec<u8>, String> {
        let url = format!("{DOWNLOAD}/v{}/{ASSET}", self.version);
        // The expected SHA-256 is pinned by GitHub before either transfer starts.
        std::thread::scope(|scope| {
            let check = scope.spawn(|| self.checksum(&format!("{url}.sha256")));
            let exe = self.fetch_exe(|source, bytes| {
                let report = |bytes| {
                    progress(Progress {
                        source: source.label(),
                        bytes,
                    })
                };
                report(bytes.len());
                http::transfer(source, &url, self.size, bytes, report)
            });
            check.join().map_err(|_| "校验文件下载中断。")??;
            exe
        })
    }
}

pub fn check() -> Result<Release, String> {
    match http::get(API, 512 * 1024) {
        Ok(data) => Release::from_api(&data),
        Err(api_error) => {
            // The public API may be rate limited. Only use our own HTTPS release asset.
            let url = format!("{LATEST}/download/1500px-export-update.json");
            let data = http::get(&url, 4096).map_err(|_| api_error)?;
            serde_json::from_slice::<Release>(&data)
                .map_err(|_| "无法识别正式版更新清单。")?
                .validate()
        }
    }
}

#[cfg(test)]
mod tests;
