//! Source audio réseau pour Symphonia : lecture par blocs avec préchargement.
//!
//! Seuls quelques blocs récents sont gardés en mémoire ; rien n'est écrit sur disque.

use crate::innertube::{RangeFetcher, StreamError};
use std::{
    collections::HashMap,
    io::{self, Read, Seek, SeekFrom},
    sync::{Arc, Condvar, Mutex, MutexGuard},
    thread,
};
use symphonia::core::io::MediaSource;

const CHUNK: u64 = 256 * 1024;
const AHEAD: u64 = 2;
const MAX_CHUNKS: usize = 24;
const MAX_ATTEMPTS: u32 = 3;

#[derive(Default)]
struct State {
    chunks: HashMap<u64, Arc<Vec<u8>>>,
    /// Bloc en cours de lecture : il est servi avant les blocs suivants.
    wanted: u64,
    error: Option<StreamError>,
    /// Remplacé ou arrêté volontairement.
    canceled: bool,
    /// Source libérée par le décodeur : le préchargement s'arrête.
    closed: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Interrompt immédiatement une lecture en attente du réseau.
#[derive(Clone)]
pub struct StreamHandle(Arc<Shared>);

impl StreamHandle {
    pub fn cancel(&self) {
        self.0.lock().canceled = true;
        self.0.changed.notify_all();
    }

    pub fn is_canceled(&self) -> bool {
        self.0.lock().canceled
    }

    pub fn error(&self) -> Option<StreamError> {
        self.0.lock().error
    }
}

pub struct StreamSource {
    shared: Arc<Shared>,
    len: u64,
    pos: u64,
}

impl StreamSource {
    pub fn new(fetcher: Arc<dyn RangeFetcher>) -> io::Result<(Self, StreamHandle)> {
        let shared = Arc::new(Shared::default());
        let len = fetcher.len();
        let worker = shared.clone();
        thread::Builder::new()
            .name("rmusic-stream".to_owned())
            .spawn(move || prefetch(&*fetcher, &worker))?;
        let handle = StreamHandle(shared.clone());
        Ok((
            Self {
                shared,
                len,
                pos: 0,
            },
            handle,
        ))
    }
}

impl Drop for StreamSource {
    fn drop(&mut self) {
        self.shared.lock().closed = true;
        self.shared.changed.notify_all();
    }
}

fn prefetch(fetcher: &dyn RangeFetcher, shared: &Shared) {
    let len = fetcher.len();
    let count = len.div_ceil(CHUNK);
    let mut attempts = 0;
    loop {
        let index = {
            let mut state = shared.lock();
            loop {
                if state.canceled || state.closed {
                    return;
                }
                let last = (state.wanted + AHEAD + 1).min(count);
                let missing = (state.wanted..last).find(|i| !state.chunks.contains_key(i));
                match missing {
                    Some(index) if state.error.is_none() => break index,
                    _ => {
                        state = shared
                            .changed
                            .wait(state)
                            .unwrap_or_else(|e| e.into_inner());
                    }
                }
            }
        };
        let start = index * CHUNK;
        let end = (start + CHUNK).min(len) - 1;
        let result = fetcher.fetch(start, end);
        let mut state = shared.lock();
        match result {
            Ok(bytes) => {
                attempts = 0;
                if state.chunks.len() >= MAX_CHUNKS {
                    let wanted = state.wanted;
                    if let Some(oldest) = state
                        .chunks
                        .keys()
                        .copied()
                        .max_by_key(|i| i.abs_diff(wanted))
                    {
                        state.chunks.remove(&oldest);
                    }
                }
                state.chunks.insert(index, Arc::new(bytes));
            }
            // Seule une coupure réseau est retentée ; un refus est définitif.
            Err(StreamError::Offline) if attempts + 1 < MAX_ATTEMPTS => {
                attempts += 1;
                let pause = std::time::Duration::from_millis(400 * u64::from(attempts));
                drop(
                    shared
                        .changed
                        .wait_timeout_while(state, pause, |s| !s.canceled && !s.closed),
                );
                continue;
            }
            Err(error) => state.error = Some(error),
        }
        drop(state);
        shared.changed.notify_all();
    }
}

impl Read for StreamSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() || self.pos >= self.len {
            return Ok(0);
        }
        let index = self.pos / CHUNK;
        let chunk = {
            let mut state = self.shared.lock();
            if state.wanted != index {
                state.wanted = index;
                self.shared.changed.notify_all();
            }
            loop {
                if state.canceled {
                    return Err(io::Error::other("lecture interrompue"));
                }
                if let Some(chunk) = state.chunks.get(&index) {
                    break chunk.clone();
                }
                if let Some(error) = state.error {
                    return Err(io::Error::other(error.as_code()));
                }
                state = self
                    .shared
                    .changed
                    .wait(state)
                    .unwrap_or_else(|e| e.into_inner());
            }
        };
        let offset = (self.pos % CHUNK) as usize;
        let available = chunk
            .get(offset..)
            .ok_or_else(|| io::Error::other("bloc incomplet"))?;
        let count = available.len().min(buf.len());
        buf[..count].copy_from_slice(&available[..count]);
        self.pos += count as u64;
        Ok(count)
    }
}

impl Seek for StreamSource {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(offset) => Some(offset),
            SeekFrom::End(delta) => self.len.checked_add_signed(delta),
            SeekFrom::Current(delta) => self.pos.checked_add_signed(delta),
        };
        self.pos = target.ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        Ok(self.pos)
    }
}

impl MediaSource for StreamSource {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.len)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    pub(crate) struct MemoryFetcher {
        pub data: Vec<u8>,
        pub fail_from: Option<(u64, StreamError)>,
        pub transient_failures: AtomicU32,
    }

    impl MemoryFetcher {
        pub fn new(data: Vec<u8>) -> Self {
            Self {
                data,
                fail_from: None,
                transient_failures: AtomicU32::new(0),
            }
        }
    }

    impl RangeFetcher for MemoryFetcher {
        fn len(&self) -> u64 {
            self.data.len() as u64
        }

        fn fetch(&self, start: u64, end: u64) -> Result<Vec<u8>, StreamError> {
            if let Some((from, error)) = self.fail_from {
                if start >= from {
                    return Err(error);
                }
            }
            if self
                .transient_failures
                .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
                .is_ok()
            {
                return Err(StreamError::Offline);
            }
            Ok(self.data[start as usize..=end as usize].to_vec())
        }
    }

    fn bytes(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i / 7 % 251) as u8).collect()
    }

    #[test]
    fn reads_whole_stream_and_seeks_across_evicted_chunks() {
        let data = bytes(CHUNK as usize * (MAX_CHUNKS + 6) + 123);
        let (mut source, _handle) =
            StreamSource::new(Arc::new(MemoryFetcher::new(data.clone()))).unwrap();
        let mut out = Vec::new();
        source.read_to_end(&mut out).unwrap();
        assert!(out == data);
        assert!(source.shared.lock().chunks.len() <= MAX_CHUNKS);

        for offset in [0, CHUNK - 3, data.len() as u64 - 10] {
            source.seek(SeekFrom::Start(offset)).unwrap();
            let mut part = [0u8; 10];
            source.read_exact(&mut part).unwrap();
            assert_eq!(part, data[offset as usize..offset as usize + 10]);
        }
        assert!(source
            .seek(SeekFrom::End(-(data.len() as i64) - 1))
            .is_err());
    }

    #[test]
    fn short_network_cut_is_retried_but_refusal_is_final() {
        let data = bytes(1_000);
        let fetcher = MemoryFetcher::new(data.clone());
        fetcher.transient_failures.store(2, Ordering::SeqCst);
        let (mut source, _handle) = StreamSource::new(Arc::new(fetcher)).unwrap();
        let mut out = Vec::new();
        source.read_to_end(&mut out).unwrap();
        assert_eq!(out, data);

        let mut fetcher = MemoryFetcher::new(bytes(CHUNK as usize * 2));
        fetcher.fail_from = Some((CHUNK, StreamError::Blocked));
        let (mut source, handle) = StreamSource::new(Arc::new(fetcher)).unwrap();
        assert!(source.read_to_end(&mut Vec::new()).is_err());
        assert_eq!(handle.error(), Some(StreamError::Blocked));
    }

    #[test]
    fn cancel_releases_a_waiting_reader() {
        struct Stuck;
        impl RangeFetcher for Stuck {
            fn len(&self) -> u64 {
                10
            }
            fn fetch(&self, _: u64, _: u64) -> Result<Vec<u8>, StreamError> {
                thread::sleep(std::time::Duration::from_secs(3));
                Err(StreamError::Offline)
            }
        }
        let (mut source, handle) = StreamSource::new(Arc::new(Stuck)).unwrap();
        let reader = thread::spawn(move || source.read(&mut [0u8; 4]).is_err());
        let started = std::time::Instant::now();
        handle.cancel();
        assert!(reader.join().unwrap());
        assert!(started.elapsed() < std::time::Duration::from_secs(2));
    }
}
