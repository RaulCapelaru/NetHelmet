//! The private channel between the app and the service. Only administrators and
//! Windows itself can open it, so a normal program cannot unblock itself.
use crate::model::{Req, Resp, Status};
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::windows::io::FromRawHandle;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Pipes::*;

const NAME: &str = r"\\.\pipe\NetHelmet.Control";
const STATUS: &str = r"\\.\pipe\NetHelmet.Status";
const MAX: usize = 32 << 20;

fn send<T: serde::Serialize>(f: &mut File, v: &T) -> io::Result<()> {
    let b = serde_json::to_vec(v)?;
    let mut m = (b.len() as u32).to_le_bytes().to_vec();
    m.extend(b);
    f.write_all(&m)?;
    f.flush()
}

fn receive<T: serde::de::DeserializeOwned>(f: &mut File) -> io::Result<T> {
    let mut n = [0u8; 4];
    f.read_exact(&mut n)?;
    let n = u32::from_le_bytes(n) as usize;
    if n > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut b = vec![0u8; n];
    f.read_exact(&mut b)?;
    Ok(serde_json::from_slice(&b)?)
}

/// Answers requests until the service ends.
pub fn serve(handle: impl Fn(Req) -> Resp + Send + Sync + 'static) -> Result<(), String> {
    let handle = std::sync::Arc::new(handle);
    let mut sd = PSECURITY_DESCRIPTOR::default();
    // Full access for Windows (SY) and elevated administrators (BA), nobody else.
    unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(windows::core::w!("D:P(A;;GA;;;SY)(A;;GA;;;BA)"), SDDL_REVISION_1, &mut sd, None) }.map_err(|e| super::err("pipe security", e))?;
    let sa = SECURITY_ATTRIBUTES { nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd.0, bInheritHandle: false.into() };
    let mut first = FILE_FLAG_FIRST_PIPE_INSTANCE;
    loop {
        let h = unsafe { CreateNamedPipeW(&super::wide(NAME), PIPE_ACCESS_DUPLEX | first, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 8, 65536, 65536, 0, Some(&sa)) };
        if h == INVALID_HANDLE_VALUE {
            let e = io::Error::last_os_error();
            if first.0 != 0 {
                return Err(super::err("pipe", e));
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
            continue;
        }
        first.0 = 0;
        let connected = unsafe { ConnectNamedPipe(h, None) }.is_ok() || io::Error::last_os_error().raw_os_error() == Some(ERROR_PIPE_CONNECTED.0 as i32);
        let mut f = unsafe { File::from_raw_handle(h.0) };
        if !connected {
            continue;
        }
        let handle = handle.clone();
        std::thread::spawn(move || {
            super::com();
            while let Ok(r) = receive::<Req>(&mut f) {
                if send(&mut f, &handle(r)).is_err() {
                    break;
                }
            }
        });
    }
}

/// Lets signed-in users read the status, and nothing more.
pub fn publish(get: impl Fn() -> Status + Send + Sync + 'static) -> Result<(), String> {
    use windows::Win32::Storage::FileSystem::{FlushFileBuffers, PIPE_ACCESS_OUTBOUND};
    let get = std::sync::Arc::new(get);
    let mut sd = PSECURITY_DESCRIPTOR::default();
    unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(windows::core::w!("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GR;;;IU)"), SDDL_REVISION_1, &mut sd, None) }.map_err(|e| super::err("status security", e))?;
    let sa = SECURITY_ATTRIBUTES { nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd.0, bInheritHandle: false.into() };
    let mut first = FILE_FLAG_FIRST_PIPE_INSTANCE;
    loop {
        let h = unsafe { CreateNamedPipeW(&super::wide(STATUS), PIPE_ACCESS_OUTBOUND | first, PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 16, 16384, 0, 0, Some(&sa)) };
        if h == INVALID_HANDLE_VALUE {
            std::thread::sleep(std::time::Duration::from_secs(2));
            continue;
        }
        first.0 = 0;
        let connected = unsafe { ConnectNamedPipe(h, None) }.is_ok() || io::Error::last_os_error().raw_os_error() == Some(ERROR_PIPE_CONNECTED.0 as i32);
        let mut f = unsafe { File::from_raw_handle(h.0) };
        if connected {
            let get = get.clone();
            std::thread::spawn(move || {
                if send(&mut f, &get()).is_ok() {
                    // Closing too early would throw away what was not read yet.
                    let _ = unsafe { FlushFileBuffers(HANDLE(std::os::windows::io::AsRawHandle::as_raw_handle(&f))) };
                }
            });
        }
    }
}

pub fn status() -> io::Result<Status> {
    use std::os::windows::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new().read(true).security_qos_flags(0x0001_0000).open(STATUS)?;
    receive(&mut f)
}

pub struct Client(File);

impl Client {
    pub fn connect() -> io::Result<Client> {
        use std::os::windows::fs::OpenOptionsExt;
        // Identification only: a fake server could not act with our rights.
        let f = std::fs::OpenOptions::new().read(true).write(true).security_qos_flags(0x0001_0000).open(NAME)?;
        Ok(Client(f))
    }
    pub fn ask(&mut self, r: &Req) -> io::Result<Resp> {
        send(&mut self.0, r)?;
        receive(&mut self.0)
    }
}
