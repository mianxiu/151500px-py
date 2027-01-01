use super::*;
use serde_json::json;

fn fixture() -> serde_json::Value {
    json!({
        "tag_name": "v1.2.3", "draft": false, "prerelease": false,
        "assets": [
            { "name": ASSET, "size": 6, "digest": format!("sha256:{}", sha256(b"MZtest").unwrap()),
              "browser_download_url": format!("{DOWNLOAD}/v1.2.3/{ASSET}") },
            { "name": format!("{ASSET}.sha256"), "size": 84,
              "browser_download_url": format!("{DOWNLOAD}/v1.2.3/{ASSET}.sha256") }
        ]
    })
}

#[test]
fn stable_versions_are_compared_numerically() {
    assert!(version("0.5.10").unwrap() > version("0.5.9").unwrap());
    assert!(version("1.0.0").unwrap() > version("0.99.99").unwrap());
    for text in ["", "v1.2.3", "1.2.3-rc1", "01.0.0", "1.2", "1.2.3/other"] {
        assert!(version(text).is_err());
    }
    let mut release = Release::from_api(fixture().to_string().as_bytes()).unwrap();
    release.version = CURRENT.into();
    assert!(!release.newer());
    release.version = "0.5.6".into();
    assert!(!release.newer());
}

#[test]
fn reject_untrusted_release_metadata() {
    for (path, value) in [
        ("/draft", json!(true)),
        ("/prerelease", json!(true)),
        ("/tag_name", json!("v1.2.4")),
        ("/assets/0/digest", json!("sha256:bad")),
        (
            "/assets/0/browser_download_url",
            json!("https://github.com/other/repo/a.exe"),
        ),
        ("/assets/0/size", json!(MAX_SIZE + 1)),
        ("/assets/1/name", json!("other.sha256")),
    ] {
        let mut data = fixture();
        *data.pointer_mut(path).unwrap() = value;
        assert!(
            Release::from_api(data.to_string().as_bytes()).is_err(),
            "{path}"
        );
    }
}

#[test]
fn require_matching_checksum_name_length_and_contents() {
    let r = Release::from_api(fixture().to_string().as_bytes()).unwrap();
    r.verify_checksum(format!("{}  {ASSET}\n", r.sha256).as_bytes())
        .unwrap();
    r.verify(b"MZtest").unwrap();
    assert!(r.verify(b"MZtes").is_err());
    assert!(r.verify(b"MZTEST").is_err());
    assert!(r
        .verify_checksum(format!("{}  wrong.exe", r.sha256).as_bytes())
        .is_err());
    assert!(r
        .verify_checksum(format!("{}  {ASSET}", "0".repeat(64)).as_bytes())
        .is_err());
}

#[test]
fn fallback_keeps_partial_bytes_and_rejects_bad_mirror_payloads() {
    let release = Release::from_api(fixture().to_string().as_bytes()).unwrap();
    let mut tried = Vec::new();
    let bytes = release
        .fetch_exe(|source, bytes| {
            tried.push(source);
            match source {
                Source::Org => {
                    bytes.extend_from_slice(b"MZt");
                    return Err("slow".into());
                }
                Source::Com => {
                    assert_eq!(bytes, b"MZt");
                    bytes.extend_from_slice(b"bad");
                }
                Source::GitHub => {
                    assert!(bytes.is_empty());
                    bytes.extend_from_slice(b"MZtest");
                }
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(tried, [Source::Org, Source::Com, Source::GitHub]);
    assert_eq!(bytes, b"MZtest");
}

#[test]
fn broken_prefix_can_be_recovered_with_a_fresh_official_download() {
    let release = Release::from_api(fixture().to_string().as_bytes()).unwrap();
    let mut attempts = 0;
    let bytes = release
        .fetch_exe(|source, bytes| {
            attempts += 1;
            match source {
                Source::Org => bytes.extend_from_slice(b"MZx"),
                Source::Com => return Err("offline".into()),
                Source::GitHub => bytes.extend_from_slice(&b"MZtest"[bytes.len()..]),
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(attempts, 4);
    assert_eq!(bytes, b"MZtest");
    assert!(release
        .fetch_exe(|_, bytes| {
            bytes.extend_from_slice(b"MZfake");
            Ok(())
        })
        .is_err());
}

#[test]
#[ignore = "downloads the current public release into memory, never installs or launches it"]
fn github_download() {
    let release = check().unwrap();
    println!("latest {} / {} bytes", release.version, release.size);
    let route = std::cell::Cell::new("");
    let bytes = release
        .download(|event| {
            if route.replace(event.source) != event.source {
                println!("selected {} at byte {}", event.source, event.bytes);
            }
        })
        .unwrap();
    assert_eq!(bytes.len(), release.size);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(ASSET);
    std::fs::write(&path, &bytes).unwrap();
    install::verify_product(&path, &release.version).unwrap();
    assert!(install::verify_product(&path, "0.0.0").is_err());
}

#[test]
#[ignore = "checks each public download source individually without running the EXE"]
fn github_download_each_source() {
    let release = check().unwrap();
    let url = format!("{DOWNLOAD}/v{}/{ASSET}", release.version);
    let mut errors = Vec::new();
    for source in SOURCES {
        let start = std::time::Instant::now();
        let mut exe = Vec::new();
        let mut checksum = Vec::new();
        let result = http::transfer(
            source,
            &format!("{url}.sha256"),
            1024,
            &mut checksum,
            |_| {},
        )
        .and_then(|_| release.verify_checksum(&checksum))
        .and_then(|_| http::transfer(source, &url, release.size, &mut exe, |_| {}))
        .and_then(|_| release.verify(&exe));
        println!(
            "{} {} {} bytes {:?} {:?}",
            release.version,
            source.label(),
            exe.len(),
            start.elapsed(),
            result
        );
        if let Err(e) = result {
            errors.push((source, e));
        }
    }
    assert!(errors.is_empty(), "{errors:?}");
}
