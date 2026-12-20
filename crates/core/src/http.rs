use std::time::Duration;

/// HTTP 请求超时配置（毫秒）
#[derive(Debug, Clone, Copy)]
pub struct HttpTimeouts {
    /// DNS 解析与 TCP 连接超时（毫秒）
    pub connect_ms: u32,
    /// 数据发送与接收超时（毫秒）
    pub receive_ms: u32,
}

impl Default for HttpTimeouts {
    fn default() -> Self {
        Self {
            connect_ms: 8_000,
            receive_ms: 15_000,
        }
    }
}

impl HttpTimeouts {
    /// 依据连接与总读取超时构造超时配置
    pub fn from_secs(connect_secs: u64, receive_secs: u64) -> Self {
        Self {
            connect_ms: Duration::from_secs(connect_secs)
                .as_millis()
                .min(i32::MAX as u128) as u32,
            receive_ms: Duration::from_secs(receive_secs)
                .as_millis()
                .min(i32::MAX as u128) as u32,
        }
    }
}

/// HTTP 响应元数据
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HttpResponseInfo {
    /// HTTP 状态码（位于 `200..300`）
    pub status_code: u16,
    /// 响应头 `Content-Length`（若存在且合法）
    pub content_length: Option<u64>,
}

/// 解析后的 HTTP/HTTPS URL 结构
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedUrl {
    /// 是否为 HTTPS 协议
    pub is_https: bool,
    /// 目标主机名或 IPv4/IPv6 地址（不含方括号与端口）
    pub host: String,
    /// 目标端口（默认 HTTP 80 / HTTPS 443）
    pub port: u16,
    /// 规范化请求路径（含前导 `/` 与查询参数，已剥离 `#fragment`）
    pub path_and_query: String,
}

/// 解析并校验 `http://` 或 `https://` URL
pub fn parse_http_url(url: &str) -> anyhow::Result<ParsedUrl> {
    let trimmed = url.trim();
    let (is_https, rest) = if let Some(s) = trimmed.strip_prefix("https://") {
        (true, s)
    } else if let Some(s) = trimmed.strip_prefix("http://") {
        (false, s)
    } else {
        anyhow::bail!("仅支持 http:// 或 https:// 协议: {trimmed}");
    };

    // 剥离 fragment（#...）
    let before_fragment = rest.split('#').next().unwrap_or(rest);

    // 拆出 authority 与 path+query
    let slash_idx = before_fragment.find('/');
    let query_idx = before_fragment.find('?');
    let split_idx = match (slash_idx, query_idx) {
        (Some(s), Some(q)) => Some(s.min(q)),
        (Some(s), None) => Some(s),
        (None, Some(q)) => Some(q),
        (None, None) => None,
    };

    let (authority, raw_tail) = match split_idx {
        Some(idx) => (&before_fragment[..idx], &before_fragment[idx..]),
        None => (before_fragment, ""),
    };

    let path_and_query = if raw_tail.is_empty() {
        "/".to_string()
    } else if raw_tail.starts_with('?') {
        format!("/{raw_tail}")
    } else {
        raw_tail.to_string()
    };

    if authority.is_empty() {
        anyhow::bail!("URL 缺少有效主机名: {trimmed}");
    }

    let default_port = if is_https { 443 } else { 80 };
    let (host, port) = if let Some(after_open) = authority.strip_prefix('[') {
        let Some(close_pos) = after_open.find(']') else {
            anyhow::bail!("URL 中 IPv6 主机格式无效: {trimmed}");
        };
        let ipv6_host = &after_open[..close_pos];
        let remainder = &after_open[close_pos + 1..];
        let port = if remainder.is_empty() {
            default_port
        } else if let Some(port_str) = remainder.strip_prefix(':') {
            port_str
                .parse::<u16>()
                .map_err(|_| anyhow::anyhow!("URL 端口号无效: {trimmed}"))?
        } else {
            anyhow::bail!("URL 主机格式无效: {trimmed}");
        };
        (ipv6_host.to_string(), port)
    } else if let Some((h, port_str)) = authority.rsplit_once(':') {
        let port = port_str
            .parse::<u16>()
            .map_err(|_| anyhow::anyhow!("URL 端口号无效: {trimmed}"))?;
        (h.to_string(), port)
    } else {
        (authority.to_string(), default_port)
    };

    if host.is_empty() {
        anyhow::bail!("URL 主机名为空: {trimmed}");
    }

    Ok(ParsedUrl {
        is_https,
        host,
        port,
        path_and_query,
    })
}

/// 发起 HTTP GET 请求并将完整响应体以 UTF-8 字符串返回（基于 Windows 原生 WinHTTP）
pub fn http_get_text(
    url: &str,
    headers: &[(&str, &str)],
    timeouts: HttpTimeouts,
) -> anyhow::Result<String> {
    let mut bytes = Vec::new();
    http_get_stream(url, headers, timeouts, |chunk, _| {
        bytes.extend_from_slice(chunk);
        Ok(())
    })?;
    String::from_utf8(bytes).map_err(|e| anyhow::anyhow!("响应体不是有效的 UTF-8 文本: {e}"))
}

/// 发起 HTTP GET 流式请求，按 64KB 分片回调响应数据并返回状态与内容长度
pub fn http_get_stream<F>(
    url: &str,
    headers: &[(&str, &str)],
    timeouts: HttpTimeouts,
    mut on_chunk: F,
) -> anyhow::Result<HttpResponseInfo>
where
    F: FnMut(&[u8], Option<u64>) -> anyhow::Result<()>,
{
    #[cfg(windows)]
    {
        windows_impl::http_get_stream_win(url, headers, timeouts, &mut on_chunk)
    }
    #[cfg(not(windows))]
    {
        let _ = (url, headers, timeouts, &mut on_chunk);
        anyhow::bail!("当前平台暂不支持原生 WinHTTP 客户端")
    }
}

#[cfg(windows)]
mod windows_impl {
    use super::{parse_http_url, HttpResponseInfo, HttpTimeouts};
    use std::ffi::{c_void, OsStr};
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::Networking::WinHttp::{
        WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
        WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE,
        WINHTTP_FLAG_SECURE, WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_QUERY_STATUS_CODE,
    };

    struct WinHttpHandle(*mut c_void);

    impl Drop for WinHttpHandle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn last_win_err(step: &str) -> anyhow::Error {
        let code = unsafe { GetLastError() };
        anyhow::anyhow!("{step} 失败 (Win32 error {code})")
    }

    pub fn http_get_stream_win(
        url: &str,
        headers: &[(&str, &str)],
        timeouts: HttpTimeouts,
        on_chunk: &mut dyn FnMut(&[u8], Option<u64>) -> anyhow::Result<()>,
    ) -> anyhow::Result<HttpResponseInfo> {
        let parsed = parse_http_url(url)?;

        let user_agent = headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("user-agent"))
            .map(|(_, v)| *v)
            .unwrap_or("widget-rs");
        let wide_ua = to_wide(user_agent);

        // 优先使用 AUTOMATIC_PROXY 自动继承 Windows 系统代理 / Clash / PAC，避免 12029 断连
        let session = unsafe {
            let auto = WinHttpOpen(
                wide_ua.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            );
            if auto.is_null() {
                WinHttpOpen(
                    wide_ua.as_ptr(),
                    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                    std::ptr::null(),
                    std::ptr::null(),
                    0,
                )
            } else {
                auto
            }
        };
        if session.is_null() {
            return Err(last_win_err("WinHttpOpen"));
        }
        let session = WinHttpHandle(session);

        let connect_ms = timeouts.connect_ms.min(i32::MAX as u32) as i32;
        let receive_ms = timeouts.receive_ms.min(i32::MAX as u32) as i32;
        unsafe {
            WinHttpSetTimeouts(session.0, connect_ms, connect_ms, receive_ms, receive_ms);
        }

        let wide_host = to_wide(&parsed.host);
        let connect = unsafe { WinHttpConnect(session.0, wide_host.as_ptr(), parsed.port, 0) };
        if connect.is_null() {
            return Err(last_win_err("WinHttpConnect"));
        }
        let connect = WinHttpHandle(connect);

        let wide_verb = to_wide("GET");
        let wide_path = to_wide(&parsed.path_and_query);
        let flags = if parsed.is_https {
            WINHTTP_FLAG_SECURE
        } else {
            0
        };
        let request = unsafe {
            WinHttpOpenRequest(
                connect.0,
                wide_verb.as_ptr(),
                wide_path.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                flags,
            )
        };
        if request.is_null() {
            return Err(last_win_err("WinHttpOpenRequest"));
        }
        let request = WinHttpHandle(request);

        for (k, v) in headers {
            if k.eq_ignore_ascii_case("user-agent") {
                continue;
            }
            let header_line = format!("{k}: {v}");
            let wide_header = to_wide(&header_line);
            let added = unsafe {
                WinHttpAddRequestHeaders(
                    request.0,
                    wide_header.as_ptr(),
                    (wide_header.len() - 1) as u32,
                    WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
                )
            };
            if added == 0 {
                return Err(last_win_err("WinHttpAddRequestHeaders"));
            }
        }

        let sent = unsafe {
            WinHttpSendRequest(
                request.0,
                std::ptr::null(),
                0,
                std::ptr::null_mut(),
                0,
                0,
                0,
            )
        };
        if sent == 0 {
            return Err(last_win_err("WinHttpSendRequest"));
        }

        let received = unsafe { WinHttpReceiveResponse(request.0, std::ptr::null_mut()) };
        if received == 0 {
            return Err(last_win_err("WinHttpReceiveResponse"));
        }

        let mut status_code: u32 = 0;
        let mut status_size = std::mem::size_of::<u32>() as u32;
        let status_ok = unsafe {
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                std::ptr::null(),
                &mut status_code as *mut _ as *mut _,
                &mut status_size,
                std::ptr::null_mut(),
            )
        };
        if status_ok == 0 {
            return Err(last_win_err("WinHttpQueryHeaders(STATUS_CODE)"));
        }
        if !(200..300).contains(&status_code) {
            anyhow::bail!("HTTP 请求返回错误状态码 {status_code}: {url}");
        }

        let content_length = query_content_length(request.0);
        let mut buf = [0u8; 64 * 1024];
        loop {
            let mut bytes_read: u32 = 0;
            let read_ok = unsafe {
                WinHttpReadData(
                    request.0,
                    buf.as_mut_ptr() as *mut _,
                    buf.len() as u32,
                    &mut bytes_read,
                )
            };
            if read_ok == 0 {
                return Err(last_win_err("WinHttpReadData"));
            }
            if bytes_read == 0 {
                break;
            }
            on_chunk(&buf[..bytes_read as usize], content_length)?;
        }

        Ok(HttpResponseInfo {
            status_code: status_code as u16,
            content_length,
        })
    }

    fn query_content_length(request: *mut c_void) -> Option<u64> {
        let mut raw_buf = [0u16; 32];
        let mut byte_len = (raw_buf.len() * std::mem::size_of::<u16>()) as u32;
        let ok = unsafe {
            WinHttpQueryHeaders(
                request,
                WINHTTP_QUERY_CONTENT_LENGTH,
                std::ptr::null(),
                raw_buf.as_mut_ptr() as *mut _,
                &mut byte_len,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return None;
        }
        let u16_len = (byte_len as usize / std::mem::size_of::<u16>()).min(raw_buf.len());
        String::from_utf16_lossy(&raw_buf[..u16_len])
            .trim_end_matches('\0')
            .trim()
            .parse::<u64>()
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_http_url_valid_cases() {
        let u1 = parse_http_url("https://api.github.com/repos/tierlabx/widget-rs/releases/latest")
            .unwrap();
        assert!(u1.is_https);
        assert_eq!(u1.host, "api.github.com");
        assert_eq!(u1.port, 443);
        assert_eq!(
            u1.path_and_query,
            "/repos/tierlabx/widget-rs/releases/latest"
        );

        let u2 = parse_http_url("http://127.0.0.1:8080?foo=bar#frag").unwrap();
        assert!(!u2.is_https);
        assert_eq!(u2.host, "127.0.0.1");
        assert_eq!(u2.port, 8080);
        assert_eq!(u2.path_and_query, "/?foo=bar");

        let u3 = parse_http_url("https://[::1]:8443/index.json").unwrap();
        assert!(u3.is_https);
        assert_eq!(u3.host, "::1");
        assert_eq!(u3.port, 8443);
        assert_eq!(u3.path_and_query, "/index.json");

        let u4 = parse_http_url("http://example.com").unwrap();
        assert!(!u4.is_https);
        assert_eq!(u4.host, "example.com");
        assert_eq!(u4.port, 80);
        assert_eq!(u4.path_and_query, "/");
    }

    #[test]
    fn test_parse_http_url_invalid_cases() {
        assert!(parse_http_url("ftp://example.com/file").is_err());
        assert!(parse_http_url("https:///only-path").is_err());
        assert!(parse_http_url("http://host:notaport/test").is_err());
        assert!(parse_http_url("https://[::1/missing-bracket").is_err());
    }
}
