use crate::http::{parse_http_url, HttpTimeouts};

/// 发起 HTTP POST JSON 请求并将响应体以 UTF-8 字符串返回（基于 Windows 原生 WinHTTP）
pub fn http_post_json(
    url: &str,
    headers: &[(&str, &str)],
    json_body: &str,
    timeouts: HttpTimeouts,
) -> anyhow::Result<String> {
    #[cfg(windows)]
    {
        windows_impl::http_post_json_win(url, headers, json_body.as_bytes(), timeouts)
    }
    #[cfg(not(windows))]
    {
        let _ = (url, headers, json_body, timeouts);
        anyhow::bail!("当前平台暂不支持原生 WinHTTP 客户端")
    }
}

#[cfg(windows)]
mod windows_impl {
    use super::{parse_http_url, HttpTimeouts};
    use std::ffi::{c_void, OsStr};
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::Networking::WinHttp::{
        WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
        WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
        WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE, WINHTTP_FLAG_SECURE,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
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

    pub fn http_post_json_win(
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
        timeouts: HttpTimeouts,
    ) -> anyhow::Result<String> {
        let parsed = parse_http_url(url)?;
        let user_agent = headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("user-agent"))
            .map(|(_, v)| *v)
            .unwrap_or("widget-rs");
        let wide_ua = to_wide(user_agent);

        let session = unsafe {
            WinHttpOpen(
                wide_ua.as_ptr(),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            )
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

        let wide_verb = to_wide("POST");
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

        let mut has_content_type = false;
        for (k, v) in headers {
            if k.eq_ignore_ascii_case("user-agent") {
                continue;
            }
            if k.eq_ignore_ascii_case("content-type") {
                has_content_type = true;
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
        if !has_content_type {
            let wide_ct = to_wide("Content-Type: application/json; charset=utf-8");
            let added = unsafe {
                WinHttpAddRequestHeaders(
                    request.0,
                    wide_ct.as_ptr(),
                    (wide_ct.len() - 1) as u32,
                    WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
                )
            };
            if added == 0 {
                return Err(last_win_err("WinHttpAddRequestHeaders(Content-Type)"));
            }
        }

        let body_len = body.len().min(u32::MAX as usize) as u32;
        let body_ptr = if body.is_empty() {
            std::ptr::null_mut()
        } else {
            body.as_ptr() as *mut c_void
        };
        let sent = unsafe {
            WinHttpSendRequest(
                request.0,
                std::ptr::null(),
                0,
                body_ptr,
                body_len,
                body_len,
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

        let mut bytes = Vec::new();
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
            bytes.extend_from_slice(&buf[..bytes_read as usize]);
        }

        let text = String::from_utf8_lossy(&bytes).into_owned();
        if !(200..300).contains(&status_code) {
            let preview: String = text.chars().take(180).collect();
            anyhow::bail!("HTTP POST 返回状态码 {status_code}: {preview}");
        }
        Ok(text)
    }
}
