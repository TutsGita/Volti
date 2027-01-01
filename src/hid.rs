// SPDX-License-Identifier: AGPL-3.0-only
//! Opens HID devices and moves reports with a time limit, always ready to stop.
//! Transfers adapted from the Volti Native prototype.
use crate::{wide, Handle};
use std::{
    mem::zeroed,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Devices::HumanInterfaceDevice::*,
    Foundation::*,
    Storage::FileSystem::*,
    System::{Threading::*, IO::*},
};

// hidclass.h
const SET_FEATURE: u32 = 0xB0191;
const GET_FEATURE: u32 = 0xB0192;

#[derive(Clone, Copy, PartialEq)]
pub enum Move {
    Read,
    Write,
    SetFeature,
    GetFeature,
}

/// What the device says about its reports.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shape {
    pub page: u16,
    pub usage: u16,
    pub input: u16,
    pub output: u16,
    pub feature: u16,
}

pub struct Hid {
    file: Handle,
    pub shape: Shape,
}

impl Hid {
    pub fn open(path: &str, write: bool) -> Option<Self> {
        unsafe {
            let access = if write { GENERIC_READ | GENERIC_WRITE } else { GENERIC_READ };
            let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
            let (path, flags) = (wide(path), FILE_FLAG_OVERLAPPED);
            let file =
                CreateFileW(path.as_ptr(), access, share, null(), OPEN_EXISTING, flags, null_mut());
            if file == INVALID_HANDLE_VALUE {
                return None;
            }
            let file = Handle(file);
            let mut data = 0;
            if HidD_GetPreparsedData(file.0, &mut data) == 0 {
                return None;
            }
            let mut caps: HIDP_CAPS = zeroed();
            let ok = HidP_GetCaps(data, &mut caps) >= 0;
            HidD_FreePreparsedData(data);
            ok.then_some(Self {
                file,
                shape: Shape {
                    page: caps.UsagePage,
                    usage: caps.Usage,
                    input: caps.InputReportByteLength,
                    output: caps.OutputReportByteLength,
                    feature: caps.FeatureReportByteLength,
                },
            })
        }
    }

    /// Moves one report and gives its size. None when it took longer than `timeout` milliseconds,
    /// when the device is gone or when `stop` was signalled.
    pub fn transfer(
        &self,
        how: Move,
        data: &mut [u8],
        timeout: u32,
        stop: HANDLE,
    ) -> Option<usize> {
        unsafe {
            let done = Handle(CreateEventW(null(), 1, 0, null()));
            let mut io: OVERLAPPED = zeroed();
            io.hEvent = done.0;
            let (file, n) = (self.file.0, data.len() as u32);
            let p = data.as_mut_ptr();
            let ok = match how {
                Move::Read => ReadFile(file, p, n, null_mut(), &mut io),
                Move::Write => WriteFile(file, p, n, null_mut(), &mut io),
                Move::SetFeature => DeviceIoControl(
                    file,
                    SET_FEATURE,
                    p.cast(),
                    n,
                    null_mut(),
                    0,
                    null_mut(),
                    &mut io,
                ),
                Move::GetFeature => {
                    DeviceIoControl(file, GET_FEATURE, null(), 0, p.cast(), n, null_mut(), &mut io)
                }
            };
            if ok == 0 && GetLastError() != ERROR_IO_PENDING {
                return None;
            }
            let events = [done.0, stop];
            if WaitForMultipleObjects(2, events.as_ptr(), 0, timeout) != WAIT_OBJECT_0 {
                CancelIoEx(file, &io);
            }
            // Waits for the end, so the buffer outlives the transfer.
            let mut moved = 0;
            (GetOverlappedResult(file, &io, &mut moved, 1) != 0).then_some(moved as usize)
        }
    }

    /// Sends a request in a frame of the size the device expects.
    pub fn send(&self, how: Move, request: &[u8], timeout: u32, stop: HANDLE) -> bool {
        let size = if how == Move::Write { self.shape.output } else { self.shape.feature } as usize;
        if !(request.len()..=512).contains(&size) {
            return false;
        }
        let mut frame = vec![0; size];
        frame[..request.len()].copy_from_slice(request);
        self.transfer(how, &mut frame, timeout, stop).is_some()
    }
}

/// A device that talks when it wants to: one read is always waiting.
pub struct Port {
    pub hid: Hid,
    pub ready: Handle,
    // Boxed: the driver keeps these addresses while a read is pending.
    io: Box<OVERLAPPED>,
    buffer: Vec<u8>,
    pending: bool,
}

impl Port {
    pub fn new(hid: Hid) -> Option<Self> {
        let input = hid.shape.input as usize;
        if !(2..=1024).contains(&input) {
            return None;
        }
        let mut port = Self {
            hid,
            ready: Handle(unsafe { CreateEventW(null(), 1, 0, null()) }),
            io: Box::new(unsafe { zeroed() }),
            buffer: vec![0; input],
            pending: false,
        };
        port.listen().then_some(port)
    }

    pub fn listening(&self) -> bool {
        self.pending
    }

    pub fn listen(&mut self) -> bool {
        unsafe {
            *self.io = zeroed();
            self.io.hEvent = self.ready.0;
            ResetEvent(self.ready.0);
            let (file, n) = (self.hid.file.0, self.buffer.len() as u32);
            let ok = ReadFile(file, self.buffer.as_mut_ptr(), n, null_mut(), &mut *self.io);
            self.pending = ok != 0 || GetLastError() == ERROR_IO_PENDING;
            self.pending
        }
    }

    /// Throws away what piled up while nobody was listening, then listens.
    pub fn listen_from_now(&mut self) -> bool {
        unsafe { HidD_FlushQueue(self.hid.file.0) };
        self.listen()
    }

    /// The report that just arrived. None when the device is gone.
    pub fn take(&mut self) -> Option<&[u8]> {
        let mut n = 0;
        let ok = unsafe { GetOverlappedResult(self.hid.file.0, &*self.io, &mut n, 0) };
        self.pending = false;
        (ok != 0 && n != 0).then(|| &self.buffer[..n as usize])
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        if self.pending {
            unsafe {
                CancelIoEx(self.hid.file.0, &*self.io);
                GetOverlappedResult(self.hid.file.0, &*self.io, &mut 0, 1);
            }
        }
    }
}
