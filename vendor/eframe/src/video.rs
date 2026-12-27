//! (Pyr, 0.16.24) Videos: each frame goes to the graphics card as its decoder made it, and the card
//! works out the picture (see `egui_wgpu::video`, and `native::video_gl` for OpenGL).
//!
//! A frame that's given here is on its texture when the window's next painted, whichever way that is
//! (see [`crate::again`]): nothing's sent for a window that isn't being painted, and of the frames that
//! came between two paints, only the last.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use egui::TextureId;
use parking_lot::Mutex;

pub use egui_wgpu::video::{Colors, Picture, Planes};

/// Something that has a frame of a video.
pub trait Frame: Send + Sync {
    /// As its decoder made it (or a picture that's made already).
    fn picture(&self) -> Picture<'_>;

    /// Its picture, worked out here (red, green, blue and opacity for each pixel), for a card that
    /// can't.
    fn rgba(&self) -> Vec<u8>;
}

/// A video's texture: a picture like any other to egui. It goes when this is dropped.
pub struct Texture(TextureId, bool);

impl Default for Texture {
    fn default() -> Self {
        // (Apart from the ones the painters number themselves, from 0.)
        static NEXT: AtomicU64 = AtomicU64::new(1 << 40);
        Self(TextureId::User(NEXT.fetch_add(1, Ordering::Relaxed)), false)
    }
}

/// How many frames there have been for the app's own window (see [`puts`]).
static PUTS: AtomicU64 = AtomicU64::new(0);

/// How many frames have been given to the videos in the app's own window, ever: another than the last time it was painted, and
/// there's something new in it. (0.17.3)
pub fn puts() -> u64 {
    PUTS.load(Ordering::Relaxed)
}

impl Texture {
    /// One for a video that's in a window of its own, beside the app's (0.17.3): its frames are nothing new to the app's.
    pub fn aside() -> Self {
        Self(Self::default().0, true)
    }

    /// To draw it with.
    pub fn id(&self) -> TextureId {
        self.0
    }

    /// The video's next frame.
    pub fn put(&self, frame: Arc<dyn Frame>) {
        if !self.1 {
            PUTS.fetch_add(1, Ordering::Relaxed);
        }
        let mut w = WAITING.lock();
        w.frames.retain(|f| f.0 != self.0);
        w.frames.push((self.0, frame));
    }

    /// Whether the last one's still to be painted. (It is till the window is, which it isn't while it's hidden.)
    pub fn waits(&self) -> bool {
        WAITING.lock().frames.iter().any(|f| f.0 == self.0)
    }
}

impl Drop for Texture {
    fn drop(&mut self) {
        let mut w = WAITING.lock();
        w.frames.retain(|f| f.0 != self.0);
        w.gone.push(self.0);
    }
}

/// What's for the next paint.
#[derive(Default)]
pub(crate) struct Waiting {
    pub frames: Vec<(TextureId, Arc<dyn Frame>)>,
    /// Videos that are over.
    pub gone: Vec<TextureId>,
}

static WAITING: Mutex<Waiting> = Mutex::new(Waiting { frames: Vec::new(), gone: Vec::new() });

pub(crate) fn take() -> Waiting {
    std::mem::take(&mut WAITING.lock())
}

/// For wgpu's painter, which has a trait of its own for it.
struct Its(Arc<dyn Frame>);

impl egui_wgpu::video::Frame for Its {
    fn picture(&self) -> Picture<'_> {
        self.0.picture()
    }
}

/// What's waiting, to wgpu's painter.
pub(crate) fn to_wgpu(painter: &mut egui_wgpu::winit::Painter) {
    let w = take();
    for id in w.gone {
        painter.free_video(id);
    }
    for (id, frame) in w.frames {
        painter.put_video(id, Arc::new(Its(frame)));
    }
}
