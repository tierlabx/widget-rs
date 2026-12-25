use std::net::IpAddr;

/// 单个 JS 插件经校验后生效的细粒度权限集合
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedPermissions {
    pub network_hosts: Vec<String>,
    pub allow_open_url: bool,
    pub allow_clipboard_write: bool,
    pub allow_notify: bool,
    pub allow_system_stats: bool,
}

impl ParsedPermissions {
    /// 将权限清单转换为 `gpui_shell::Capabilities`（网络域名按插件严格白名单）
    pub fn to_capabilities(&self) -> gpui_shell::Capabilities {
        gpui_shell::Capabilities::new().network_hosts(self.network_hosts.clone())
    }
}

/// 校验 `network:<host>` 中的主机名合法性，拒绝通配符、本机回环及私有内网段
pub fn validate_network_host(raw: &str) -> bool {
    let host = raw.trim().to_ascii_lowercase();
    if host.is_empty() || host.len() > 253 {
        return false;
    }
    if host == "fetch" || host.contains('*') || host.contains('/') || host.contains(':') {
        return false;
    }
    if host.contains(char::is_whitespace) || host.starts_with('.') || host.ends_with('.') {
        return false;
    }
    if host == "localhost" || host.ends_with(".localhost") || host.ends_with(".local") {
        return false;
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        return !is_private_or_loopback_ip(ip);
    }
    host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    })
}

fn is_private_or_loopback_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback() || v4.is_private() || v4.is_link_local() || v4.is_unspecified()
        }
        IpAddr::V6(v6) => {
            v6.is_loopback() || v6.is_unspecified() || (v6.segments()[0] & 0xfe00) == 0xfc00
        }
    }
}

/// 解析 `manifest.json` 的 `permissions` 字段为结构化能力集合
pub fn parse_permissions(perms: &[String]) -> ParsedPermissions {
    let mut parsed = ParsedPermissions::default();
    for raw in perms {
        let trimmed = raw.trim();
        let lower = trimmed.to_ascii_lowercase();
        if let Some(host) = lower.strip_prefix("network:") {
            let clean = host.trim();
            if validate_network_host(clean) && !parsed.network_hosts.iter().any(|h| h == clean) {
                parsed.network_hosts.push(clean.to_string());
            }
        } else {
            match lower.as_str() {
                "desktop:open_url" => parsed.allow_open_url = true,
                "desktop:clipboard_write" => parsed.allow_clipboard_write = true,
                "desktop:notify" => parsed.allow_notify = true,
                "system:stats" => parsed.allow_system_stats = true,
                _ => {}
            }
        }
    }
    parsed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_network_host_accepts_public_domains() {
        assert!(validate_network_host("www.amap.com"));
        assert!(validate_network_host("whois.pconline.com.cn"));
        assert!(validate_network_host("api.open-meteo.com"));
        assert!(validate_network_host("wttr.in"));
    }

    #[test]
    fn test_validate_network_host_rejects_unsafe_targets() {
        assert!(!validate_network_host("*"));
        assert!(!validate_network_host("*.example.com"));
        assert!(!validate_network_host("fetch"));
        assert!(!validate_network_host("localhost"));
        assert!(!validate_network_host("sub.localhost"));
        assert!(!validate_network_host("127.0.0.1"));
        assert!(!validate_network_host("0.0.0.0"));
        assert!(!validate_network_host("10.0.0.1"));
        assert!(!validate_network_host("192.168.1.1"));
        assert!(!validate_network_host("172.16.0.5"));
        assert!(!validate_network_host("169.254.1.1"));
        assert!(!validate_network_host("::1"));
        assert!(!validate_network_host("https://www.amap.com"));
    }

    #[test]
    fn test_parse_permissions_extracts_all_capabilities() {
        let perms = vec![
            "network:www.amap.com".to_string(),
            "network:WWW.AMAP.COM".to_string(),
            "network:*".to_string(),
            "network:127.0.0.1".to_string(),
            "desktop:open_url".to_string(),
            "desktop:clipboard_write".to_string(),
            "desktop:notify".to_string(),
            "system:stats".to_string(),
        ];
        let parsed = parse_permissions(&perms);
        assert_eq!(parsed.network_hosts, vec!["www.amap.com"]);
        assert!(parsed.allow_open_url);
        assert!(parsed.allow_clipboard_write);
        assert!(parsed.allow_notify);
        assert!(parsed.allow_system_stats);
    }
}
