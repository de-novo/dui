//! Use the Windows WebSocket client against Chrome's ephemeral loopback endpoint.
use super::{Duration, Instant, Result, thread};
use std::{ffi::c_void, io, path::Path, ptr::null};
use windows_sys::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET,
    WINHTTP_WEB_SOCKET_UTF8_FRAGMENT_BUFFER_TYPE, WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE,
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts, WinHttpWebSocketCompleteUpgrade,
    WinHttpWebSocketReceive, WinHttpWebSocketSend,
};
struct Handle(*mut c_void);
impl Handle {
    fn checked(value: *mut c_void) -> io::Result<Self> {
        if value.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(value))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: each handle is owned by exactly one wrapper and closed once.
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn success(value: i32) -> io::Result<()> {
    if value == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
fn check(code: u32) -> io::Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code as i32))
    }
}
// Fields drop in order, closing the upgraded socket before its parents.
pub(super) struct Transport {
    socket: Handle,
    _connection: Handle,
    _session: Handle,
}
impl Transport {
    pub(super) fn connect(profile: &Path, timeout: Duration) -> Result<Self> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Ok(text) = std::fs::read_to_string(profile.join("DevToolsActivePort")) {
                let mut lines = text.lines();
                if let (Some(port), Some(path)) = (lines.next(), lines.next())
                    && path.starts_with("/devtools/browser/")
                    && !path.contains('\0')
                {
                    return Self::open(port.parse()?, path, timeout);
                }
            }
            if Instant::now() >= deadline {
                return Err("Chrome did not publish a DevTools endpoint".into());
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
    fn open(port: u16, path: &str, timeout: Duration) -> Result<Self> {
        let ms = i32::try_from(timeout.as_millis())?;
        // SAFETY: synchronous WinHTTP calls use live parent handles, NUL-terminated
        // strings for the duration of each call and no optional buffers.
        unsafe {
            let session = Handle::checked(WinHttpOpen(
                wide("dui-audit").as_ptr(),
                WINHTTP_ACCESS_TYPE_NO_PROXY,
                null(),
                null(),
                0,
            ))?;
            success(WinHttpSetTimeouts(session.0, ms, ms, ms, ms))?;
            let connection = Handle::checked(WinHttpConnect(
                session.0,
                wide("127.0.0.1").as_ptr(),
                port,
                0,
            ))?;
            let request = Handle::checked(WinHttpOpenRequest(
                connection.0,
                null(),
                wide(path).as_ptr(),
                null(),
                null(),
                null(),
                0,
            ))?;
            success(WinHttpSetOption(
                request.0,
                WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET,
                null(),
                0,
            ))?;
            success(WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0))?;
            success(WinHttpReceiveResponse(request.0, std::ptr::null_mut()))?;
            let socket = Handle::checked(WinHttpWebSocketCompleteUpgrade(request.0, 0))?;
            Ok(Self {
                socket,
                _connection: connection,
                _session: session,
            })
        }
    }
    pub(super) fn send(&self, bytes: &[u8]) -> Result<()> {
        // SAFETY: WinHTTP reads exactly the byte slice during this synchronous call.
        check(unsafe {
            WinHttpWebSocketSend(
                self.socket.0,
                WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE,
                bytes.as_ptr().cast(),
                bytes.len().try_into()?,
            )
        })?;
        Ok(())
    }
    pub(super) fn receive(&self, deadline: Instant) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut buf = [0u8; 16384];
        while Instant::now() < deadline {
            let mut read = 0;
            let mut kind = 0;
            // SAFETY: the supplied length matches the writable buffer, and both
            // output parameters remain live until the synchronous receive completes.
            check(unsafe {
                WinHttpWebSocketReceive(
                    self.socket.0,
                    buf.as_mut_ptr().cast(),
                    buf.len() as u32,
                    &mut read,
                    &mut kind,
                )
            })?;
            bytes.extend_from_slice(&buf[..read as usize]);
            if bytes.len() > 32 * 1024 * 1024 {
                return Err("DevTools message exceeded 32 MiB".into());
            }
            if kind == WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE {
                return Ok(bytes);
            }
            if kind != WINHTTP_WEB_SOCKET_UTF8_FRAGMENT_BUFFER_TYPE {
                return Err("unexpected Chrome WebSocket frame".into());
            }
        }
        Err("timed out reading Chrome response".into())
    }
}
