// SPDX-License-Identifier: AGPL-3.0-only
//! Starts and stops the two threads that read devices.
use crate::{board::Board, listen, poll, Handle};
use std::{ptr::null, sync::Arc, thread};
use windows_sys::Win32::{Foundation::HANDLE, System::Threading::*};

pub struct Worker {
    stop: Handle,
    scan: [Handle; 2],
    threads: Vec<thread::JoinHandle<()>>,
}

impl Worker {
    pub fn start(board: &Arc<Board>) -> Option<Self> {
        let event = |manual| Handle(unsafe { CreateEventW(null(), manual, 0, null()) });
        let mut worker = Self { stop: event(1), scan: [event(0), event(0)], threads: vec![] };
        let readers: [fn(&Board, Handle, Handle); 2] = [listen::run, poll::run];
        for (run, scan) in readers.into_iter().zip(&worker.scan) {
            let (stop, scan) = (worker.stop.copy()? as usize, scan.copy()? as usize);
            let board = board.clone();
            let thread = thread::Builder::new()
                .stack_size(128 * 1024)
                .spawn(move || run(&board, Handle(stop as HANDLE), Handle(scan as HANDLE)))
                .ok()?;
            worker.threads.push(thread);
        }
        Some(worker)
    }

    pub fn scan(&self) {
        for event in &self.scan {
            unsafe { SetEvent(event.0) };
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        unsafe { SetEvent(self.stop.0) };
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        ptr::null_mut,
        time::{Duration, Instant},
    };

    #[test]
    fn stops_at_once() {
        let board = Arc::new(Board::new(null_mut(), 0));
        let worker = Worker::start(&board).unwrap();
        let start = Instant::now();
        drop(worker);
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    /// Talks to the devices of this PC: `cargo test real -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_devices() {
        let board = Arc::new(Board::new(null_mut(), 0));
        let _worker = Worker::start(&board).unwrap();
        let limit = std::env::var("VOLTI_SECONDS").ok().and_then(|s| s.parse().ok());
        let (start, mut before, mut ready) = (Instant::now(), vec![], false);
        while start.elapsed().as_secs() < limit.unwrap_or(20) {
            let now = board.all();
            if now != before || board.ready() != ready {
                ready = board.ready();
                println!("{:>5.1}s ready={ready}", start.elapsed().as_secs_f32());
                for s in &now {
                    println!(
                        "       {:?} {:?} {:?} {:?} {}",
                        s.kind, s.name, s.link, s.reading, s.id
                    );
                }
                before = now;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
}
