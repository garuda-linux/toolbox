//! A buffered reader for stdin of `apply`, which carries passwords right
//! behind the request. A byte is overwritten as soon as it is consumed,
//! and the whole buffer when the reader is dropped.

#[cfg(test)]
mod tests;

use std::io::{self, BufRead, Read};
use std::os::fd::AsFd;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::retry_on_intr;
use zeroize::{Zeroize as _, Zeroizing};

/// As large as `BufReader`'s.
const CAPACITY: usize = 8 << 10;

#[derive(Debug)]
pub struct WipingReader<R> {
    inner: R,
    buffer: Zeroizing<Vec<u8>>,
    start: usize,
    end: usize,
}

impl<R> WipingReader<R> {
    pub fn new(inner: R) -> Self {
        Self {
            inner,
            buffer: Zeroizing::new(vec![0; CAPACITY]),
            start: 0,
            end: 0,
        }
    }

    #[cfg(test)]
    fn held(&self) -> &[u8] {
        &self.buffer
    }
}

impl<R> WipingReader<R>
where
    R: AsFd,
{
    /// Whether everything that came so far is read, asked without a wait.
    /// `false` once the input ended.
    pub fn read_out(&self) -> bool {
        let mut fds = [PollFd::new(&self.inner, PollFlags::IN)];

        self.start >= self.end
            && retry_on_intr(|| poll(&mut fds, Some(&Timespec::default()))) == Ok(0)
    }
}

impl<R> Read for WipingReader<R>
where
    R: Read,
{
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut available = self.fill_buf()?;
        let count = available.read(buf)?;

        self.consume(count);
        Ok(count)
    }
}

impl<R> BufRead for WipingReader<R>
where
    R: Read,
{
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.start >= self.end {
            // A failed read must not hand out the wiped bytes as data.
            self.start = 0;
            self.end = 0;
            self.end = self.inner.read(&mut self.buffer)?;
        }

        Ok(self.buffer.get(self.start..self.end).unwrap_or_default())
    }

    fn consume(&mut self, amount: usize) {
        let end = self.start.saturating_add(amount).min(self.end);

        if let Some(consumed) = self.buffer.get_mut(self.start..end) {
            consumed.zeroize();
        }

        self.start = end;
    }
}
