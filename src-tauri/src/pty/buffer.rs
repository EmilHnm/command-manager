use std::sync::Mutex;

/// Byte-capped ring. Oldest bytes are overwritten. Never writes to disk.
pub struct RingBuffer {
    buf: Vec<u8>,
    cap: usize,
    start: usize,
    len: usize,
    total: u64,
}

impl RingBuffer {
    pub fn new(cap: usize) -> Self {
        let cap = cap.max(1);
        Self {
            buf: vec![0; cap],
            cap,
            start: 0,
            len: 0,
            total: 0,
        }
    }

    pub fn capacity(&self) -> usize {
        self.cap
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn push(&mut self, mut data: &[u8]) {
        self.total += data.len() as u64;
        if data.len() > self.cap {
            data = &data[data.len() - self.cap..];
        }
        for &b in data {
            if self.len == self.cap {
                self.start = (self.start + 1) % self.cap;
            } else {
                self.len += 1;
            }
            let tail = (self.start + self.len - 1) % self.cap;
            self.buf[tail] = b;
        }
    }

    /// Bytes ever pushed (the absolute offset of the next byte).
    pub fn total_pushed(&self) -> u64 {
        self.total
    }

    /// Absolute offset of the oldest byte still kept.
    pub fn oldest_offset(&self) -> u64 {
        self.total - self.len as u64
    }

    /// Up to `max` bytes starting `skip` bytes after the oldest kept byte.
    pub fn read_at(&self, skip: usize, max: usize) -> Vec<u8> {
        if skip >= self.len {
            return Vec::new();
        }
        let n = max.min(self.len - skip);
        let first = (self.start + skip) % self.cap;
        let head = n.min(self.cap - first);
        let mut out = Vec::with_capacity(n);
        out.extend_from_slice(&self.buf[first..first + head]);
        out.extend_from_slice(&self.buf[..n - head]);
        out
    }

    /// Chronological recent output for PTY reattach.
    pub fn snapshot(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.len);
        for i in 0..self.len {
            out.push(self.buf[(self.start + i) % self.cap]);
        }
        out
    }
}

pub type SharedBuffer = Mutex<RingBuffer>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_newest_bytes() {
        let mut r = RingBuffer::new(4);
        r.push(b"abcd");
        assert_eq!(r.snapshot(), b"abcd");
        r.push(b"ef");
        assert_eq!(r.snapshot(), b"cdef");
        r.push(b"xyz");
        assert_eq!(r.snapshot(), b"fxyz");
    }

    #[test]
    fn counts_total_and_reads_ranges() {
        let mut r = RingBuffer::new(4);
        r.push(b"abcdef");
        assert_eq!(r.total_pushed(), 6);
        assert_eq!(r.oldest_offset(), 2);
        assert_eq!(r.read_at(0, 10), b"cdef");
        assert_eq!(r.read_at(1, 2), b"de");
        assert_eq!(r.read_at(4, 2), b"");
    }

    #[test]
    fn truncates_oversize_write() {
        let mut r = RingBuffer::new(3);
        r.push(b"hello");
        assert_eq!(r.snapshot(), b"llo");
    }
}
