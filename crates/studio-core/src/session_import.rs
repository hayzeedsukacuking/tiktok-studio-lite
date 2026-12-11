use std::fs;
use std::path::{Path, PathBuf};

pub fn default_original_tiktok_appdata() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|roaming| PathBuf::from(roaming).join("TikTok LIVE Studio"))
}

pub fn copy_original_session_storage(
    src_appdata_dir: &Path,
    dst_userdata_dir: &Path,
) -> Result<usize, String> {
    if !src_appdata_dir.exists() {
        return Err(format!(
            "TikTok LIVE Studio AppData directory not found at {}",
            src_appdata_dir.display()
        ));
    }

    let candidates: &[(&str, &str)] = &[
        ("Local State", "Local State"),
        ("Network/Cookies", "Network/Cookies"),
        ("Network/Cookies-journal", "Network/Cookies-journal"),
        ("Preferences", "Preferences"),
    ];

    fs::create_dir_all(dst_userdata_dir.join("Network"))
        .map_err(|e| format!("Failed to prepare .userdata/Network directory: {e}"))?;

    let mut copied = 0usize;
    for (rel_src, rel_dst) in candidates {
        let s = src_appdata_dir.join(rel_src);
        if s.is_file() {
            let d = dst_userdata_dir.join(rel_dst);
            if let Some(parent) = d.parent() {
                let _ = fs::create_dir_all(parent);
            }
            fs::copy(&s, &d).map_err(|e| {
                format!(
                    "Failed to copy {} (make sure the original TikTok LIVE Studio app is closed): {e}",
                    s.display()
                )
            })?;
            copied += 1;
        }
    }

    if copied == 0 {
        return Err("No Cookies session file found in local TikTok LIVE Studio AppData.".into());
    }
    Ok(copied)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_network_cookies_into_isolated_userdata_without_mutating_source() {
        let base = std::env::temp_dir().join(format!("ttl_sess_test_{}", std::process::id()));
        let src = base.join("orig");
        let dst = base.join("isolated");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(src.join("Network")).unwrap();
        fs::write(src.join("Network").join("Cookies"), b"sqlite-cookie-bytes").unwrap();
        fs::write(src.join("Local State"), b"{\"os_crypt\":{}}").unwrap();

        let copied = copy_original_session_storage(&src, &dst).expect("copy session");
        assert!(copied >= 2);
        assert_eq!(
            fs::read(dst.join("Network").join("Cookies")).unwrap(),
            b"sqlite-cookie-bytes"
        );
        assert_eq!(
            fs::read(src.join("Network").join("Cookies")).unwrap(),
            b"sqlite-cookie-bytes"
        );
        let _ = fs::remove_dir_all(&base);
    }
}
