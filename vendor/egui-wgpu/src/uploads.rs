//! What's on its way to the graphics card (Pyr 0.16.24).
//!
//! wgpu makes a buffer for everything written to the card (each picture, each paint's triangles),
//! writes into it, and lets go of it once the card has it. The driver doesn't give that memory back
//! at once, and on Blue's PC (DirectX 12, an RTX 4070 Ti) hardly at all: one picture of 4096 by 4096
//! left the program 64 MB bigger, for good, and a 1080p video took five buffers of 8 MB in turn.
//!
//! Here everything goes through the same few buffers, used again and again: each stays open to be
//! written in, is lent to the card for the paint it's part of, and comes back. A big picture goes a
//! strip at a time, and there's never more than `MOST` on its way.

use std::sync::mpsc;
use web_time::{Duration, Instant};

/// A paint of the window fits in one of these...
const SMALL: u64 = 1 << 20;
/// ...and pictures go in these: a frame of a 1080p video is 3.3 MB.
const LARGE: u64 = 4 << 20;
/// Bytes the card has, or is about to have, before it's waited for.
const MOST: u64 = 12 << 20;
/// How long ones that aren't wanted any more are kept.
const KEEP: Duration = Duration::from_secs(3);

pub struct Uploads {
    /// Open to be written in, and when they were last wanted.
    ready: Vec<(wgpu::Buffer, Instant)>,
    /// The one being written in, and how much of it's taken.
    open: Option<(wgpu::Buffer, u64)>,
    /// Written in: the commands that copy from them are about to be submitted.
    written: Vec<wgpu::Buffer>,
    /// Bytes lent to the card.
    lent: u64,
    /// Back from the card.
    back: (mpsc::Sender<wgpu::Buffer>, mpsc::Receiver<wgpu::Buffer>),
}

impl Default for Uploads {
    fn default() -> Self {
        Self { ready: Vec::new(), open: None, written: Vec::new(), lent: 0, back: mpsc::channel() }
    }
}

/// Where to write: what's copied from it is `at` bytes into `buffer`.
pub struct Room {
    pub buffer: wgpu::Buffer,
    pub at: u64,
    pub bytes: wgpu::BufferViewMut,
}

impl Uploads {
    /// `n` bytes (at most `LARGE`) to write in, for `encoder`'s commands to copy from.
    fn room(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, n: u64) -> Room {
        debug_assert!(n <= LARGE, "{n} bytes at once");
        // (DirectX 12 copies a picture from a place that's a multiple of 512.)
        const ALIGN: u64 = 512;
        let n = n.next_multiple_of(8);
        let fits = self.open.as_ref().is_some_and(|(b, taken)| taken + n <= b.size());
        if !fits {
            self.close();
            self.collect();
            let held = self.lent + self.written.iter().map(|b| b.size()).sum::<u64>();
            if held > 0 && held + n > MOST {
                self.submit_now(device, queue, encoder);
            }
            // The smallest one that's big enough, or a new one. (wgpu says what the card's done with
            // when it's asked: the paint before this one's long over.)
            let fit = |ready: &[(wgpu::Buffer, Instant)]| (0..ready.len()).filter(|&i| ready[i].0.size() >= n).min_by_key(|&i| ready[i].0.size());
            if fit(&self.ready).is_none() && self.lent > 0 {
                let _ = device.poll(wgpu::PollType::Poll);
                self.collect();
            }
            let b = match fit(&self.ready) {
                Some(i) => self.ready.swap_remove(i).0,
                None => device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("egui_uploads"),
                    size: if n <= SMALL { SMALL } else { LARGE },
                    usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: true,
                }),
            };
            self.open = Some((b, 0));
        }
        let (b, taken) = self.open.as_mut().expect("just opened");
        let at = *taken;
        *taken = (at + n).next_multiple_of(ALIGN);
        Room { buffer: b.clone(), at, bytes: b.slice(at..at + n).get_mapped_range_mut() }
    }

    /// Done with the one being written in.
    fn close(&mut self) {
        if let Some((b, _)) = self.open.take() {
            b.unmap();
            self.written.push(b);
        }
    }

    /// Before the commands that copy from what's been written are submitted.
    pub fn before_submit(&mut self) {
        self.close();
    }

    /// Once they are: the card has it, and gives it back when it's done.
    pub fn submitted(&mut self) {
        for b in self.written.drain(..) {
            self.lent += b.size();
            let (tx, same) = (self.back.0.clone(), b.clone());
            b.slice(..).map_async(wgpu::MapMode::Write, move |r| {
                // (Not if the card's gone: then neither is there anyone to give it to.)
                if r.is_ok() {
                    let _ = tx.send(same);
                }
            });
        }
        self.collect();
    }

    /// What's come back; and the ones nobody has wanted for a while go.
    fn collect(&mut self) {
        let now = Instant::now();
        while let Ok(b) = self.back.1.try_recv() {
            self.lent = self.lent.saturating_sub(b.size());
            self.ready.push((b, now));
        }
        self.ready.retain(|(_, since)| now.duration_since(*since) < KEEP);
    }

    /// Submits what there is so far, and waits for the card to have taken it.
    fn submit_now(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder) {
        self.close();
        let next = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("encoder, on") });
        queue.submit([std::mem::replace(encoder, next).finish()]);
        self.submitted();
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        self.collect();
        // (What isn't back by now won't be.)
        self.lent = 0;
    }

    /// A picture, or a part of one, onto `texture`: `size` pixels of `depth` bytes each at `to`, their
    /// rows `stride` bytes apart in `from`.
    #[expect(clippy::too_many_arguments)]
    pub fn picture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
        to: [u32; 2],
        size: [u32; 2],
        depth: u32,
        from: &[u8],
        stride: usize,
    ) {
        let [w, h] = size;
        if w == 0 || h == 0 {
            return;
        }
        let row = (w * depth) as usize;
        // (Its rows start at multiples of 256 on their way.)
        let pitch = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize);
        let most = (LARGE as usize / pitch).max(1) as u32;
        let mut y = 0;
        while y < h {
            let rows = most.min(h - y);
            let mut room = self.room(device, queue, encoder, (pitch * rows as usize) as u64);
            for (r, line) in room.bytes.chunks_exact_mut(pitch).enumerate() {
                let start = (y as usize + r) * stride;
                line[..row].copy_from_slice(&from[start..start + row]);
            }
            drop(room.bytes);
            encoder.copy_buffer_to_texture(
                wgpu::TexelCopyBufferInfo {
                    buffer: &room.buffer,
                    layout: wgpu::TexelCopyBufferLayout { offset: room.at, bytes_per_row: Some(pitch as u32), rows_per_image: None },
                },
                wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: to[0], y: to[1] + y, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::Extent3d { width: w, height: rows, depth_or_array_layers: 1 },
            );
            y += rows;
        }
    }

    /// `parts`, one after another, into `into` from its start. (`total`: how long they are together, a
    /// multiple of 4.)
    pub fn buffer<'a>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        into: &wgpu::Buffer,
        total: u64,
        mut parts: impl Iterator<Item = &'a [u8]>,
    ) {
        let mut part: &[u8] = &[];
        let mut done = 0;
        while done < total {
            let n = (total - done).min(LARGE);
            let mut room = self.room(device, queue, encoder, n);
            let mut left = &mut room.bytes[..n as usize];
            while !left.is_empty() {
                if part.is_empty() {
                    part = parts.next().expect("as much as there was said to be");
                    continue;
                }
                let k = part.len().min(left.len());
                let (here, on) = left.split_at_mut(k);
                here.copy_from_slice(&part[..k]);
                (left, part) = (on, &part[k..]);
            }
            drop(room.bytes);
            encoder.copy_buffer_to_buffer(&room.buffer, room.at, into, done, n);
            done += n;
        }
    }
}
