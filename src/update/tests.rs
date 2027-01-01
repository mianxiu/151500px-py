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
#[ignore = "downloads the current public release into memory, never installs or launches it"]
fn github_download() {
    let release = check().unwrap();
    println!("latest {} / {} bytes", release.version, release.size);
    let bytes = release.download(|_| {}).unwrap();
    assert_eq!(bytes.len(), release.size);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(ASSET);
    std::fs::write(&path, &bytes).unwrap();
    install::verify_product(&path, &release.version).unwrap();
    assert!(install::verify_product(&path, "0.0.0").is_err());
}
