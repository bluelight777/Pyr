//! The other way to capture a screen (Windows, 0.16.24): a copy of what the monitor's showing (DXGI's
//! desktop duplication), for when Windows' own screen capture doesn't keep up.
//!
//! Gonz's share on an AMD card was 8 pictures a second whether the card or the processor encoded it, so
//! what was slow came before either. Windows' capture (`capture::win`) has the desktop drawn once more
//! for every frame, by the same card a game's keeping busy. This doesn't: each new picture on the
//! monitor is there to be copied, as Sunshine and Parsec take them. It's only the other way, because the
//! first does well for everyone else, takes a single window too, and draws the pointer by itself.
//!
//! Whether the first one's keeping up is told by this too (`Count`): how many pictures the monitor
//! showed, against how many came (`health::starved`, and `Eyes` in `video`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use tracing::{debug, info, warn};
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP;
use windows::Win32::Graphics::Direct3D10::ID3D10Multithread;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::core::Interface;

use super::capture::{CaptureHandle, Captured, FrameSlot};
use super::pointer::{Kind, Shape, shape};
use super::{border, hw, ink_overlay};

/// A monitor being duplicated.
struct Screen {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    output: IDXGIOutput1,
    copy: Option<IDXGIOutputDuplication>,
    size: (u32, u32),
}

/// What came of asking for the next picture.
enum Next {
    /// What's new, and the whole screen as it is.
    Here(DXGI_OUTDUPL_FRAME_INFO, ID3D11Texture2D),
    /// Nothing, in the time given.
    Nothing,
    /// Windows took the copy back (another desktop, like the one that asks for an administrator's
    /// password; another resolution).
    Lost,
}

impl Screen {
    fn open(monitor: isize) -> Result<Screen> {
        let on = HMONITOR(monitor as *mut std::ffi::c_void);
        // (Only the card the monitor's plugged into can copy it.)
        let (device, context) = windows_capture::d3d11::create_d3d_device_on(hw::card_for(Some(monitor), None)).map_err(|e| anyhow!("{e}"))?;
        let output = unsafe {
            let card = device.cast::<IDXGIDevice>()?.GetAdapter()?;
            (0..16).map_while(|i| card.EnumOutputs(i).ok()).find(|o| o.GetDesc().is_ok_and(|d| d.Monitor == on)).context("the screen isn't on that card")?.cast::<IDXGIOutput1>()?
        };
        let mut s = Screen { device, context, output, copy: None, size: (0, 0) };
        s.again()?;
        Ok(s)
    }

    /// Starts copying it (again).
    fn again(&mut self) -> Result<()> {
        self.copy = None;
        let copy = unsafe { self.output.DuplicateOutput(&self.device) }.context("Windows won't copy that screen")?;
        let d = unsafe { copy.GetDesc() };
        // (A monitor turned on its side is given lying down: left to Windows' own capture.)
        if d.Rotation != DXGI_MODE_ROTATION_IDENTITY && d.Rotation != DXGI_MODE_ROTATION_UNSPECIFIED {
            bail!("the screen's turned on its side");
        }
        self.size = (d.ModeDesc.Width, d.ModeDesc.Height);
        self.copy = Some(copy);
        Ok(())
    }

    /// The next picture, within `ms`. (Given back with `done`, soon: Windows holds the ones after it.)
    fn next(&self, ms: u32) -> Result<Next> {
        let Some(copy) = &self.copy else { return Ok(Next::Lost) };
        let (mut info, mut there) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
        match unsafe { copy.AcquireNextFrame(ms, &mut info, &mut there) } {
            Ok(()) => Ok(Next::Here(info, there.context("no picture")?.cast()?)),
            Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => Ok(Next::Nothing),
            Err(e) if e.code() == DXGI_ERROR_ACCESS_LOST || e.code() == E_ACCESSDENIED => Ok(Next::Lost),
            Err(e) => Err(e.into()),
        }
    }

    fn done(&self) {
        if let Some(copy) = &self.copy {
            let _ = unsafe { copy.ReleaseFrame() };
        }
    }
}

// --- The pointer --------------------------------------------------------------------------------

/// What draws the pointer.
struct Pen {
    corners: ID3D11VertexShader,
    color: ID3D11PixelShader,
    place: ID3D11Buffer,
    over: ID3D11BlendState,
    turns: ID3D11BlendState,
    both_sides: ID3D11RasterizerState,
}

impl Pen {
    fn new(d: &ID3D11Device) -> Result<Pen> {
        unsafe {
            let (mut corners, mut color, mut place, mut over, mut turns, mut both_sides) = (None, None, None, None, None, None);
            d.CreateVertexShader(include_bytes!("../../assets/shaders/pointer.vs.dxbc"), None, Some(&mut corners))?;
            d.CreatePixelShader(include_bytes!("../../assets/shaders/pointer.ps.dxbc"), None, Some(&mut color))?;
            let b = D3D11_BUFFER_DESC { ByteWidth: 16, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            d.CreateBuffer(&b, None, Some(&mut place))?;
            let blend = |src, dst, out: &mut Option<ID3D11BlendState>| {
                let mut b = D3D11_BLEND_DESC::default();
                b.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                    BlendEnable: true.into(),
                    SrcBlend: src,
                    DestBlend: dst,
                    BlendOp: D3D11_BLEND_OP_ADD,
                    SrcBlendAlpha: D3D11_BLEND_ZERO,
                    DestBlendAlpha: D3D11_BLEND_ONE,
                    BlendOpAlpha: D3D11_BLEND_OP_ADD,
                    RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
                };
                d.CreateBlendState(&b, Some(out))
            };
            blend(D3D11_BLEND_SRC_ALPHA, D3D11_BLEND_INV_SRC_ALPHA, &mut over)?;
            blend(D3D11_BLEND_INV_DEST_COLOR, D3D11_BLEND_INV_SRC_COLOR, &mut turns)?;
            let r = D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, ..Default::default() };
            d.CreateRasterizerState(&r, Some(&mut both_sides))?;
            let made = || anyhow!("the pointer can't be drawn");
            Ok(Pen {
                corners: corners.ok_or_else(made)?,
                color: color.ok_or_else(made)?,
                place: place.ok_or_else(made)?,
                over: over.ok_or_else(made)?,
                turns: turns.ok_or_else(made)?,
                both_sides: both_sides.ok_or_else(made)?,
            })
        }
    }
}

/// The pointer on this screen: Windows gives the picture without it, and says where it is and what it
/// looks like when either changes.
#[derive(Default)]
struct Pointer {
    pen: Option<Pen>,
    at: (i32, i32),
    shown: bool,
    size: (u32, u32),
    /// Its picture, and what it turns over, each with how it's drawn on.
    over: Option<ID3D11ShaderResourceView>,
    turns: Option<ID3D11ShaderResourceView>,
    bytes: Vec<u8>,
}

impl Pointer {
    /// What `info` says of it. Whether it's anything new.
    fn heard(&mut self, s: &Screen, info: &DXGI_OUTDUPL_FRAME_INFO) -> bool {
        if info.LastMouseUpdateTime == 0 {
            return false;
        }
        let was = (self.at, self.shown);
        self.shown = info.PointerPosition.Visible.as_bool();
        if self.shown {
            self.at = (info.PointerPosition.Position.x, info.PointerPosition.Position.y);
        }
        let mut new = was != (self.at, self.shown);
        if info.PointerShapeBufferSize > 0 {
            match self.look(s, info.PointerShapeBufferSize) {
                Ok(()) => new = true,
                Err(e) => debug!("video: the pointer's shape: {e:#}"),
            }
        }
        new
    }

    /// Takes its new shape.
    fn look(&mut self, s: &Screen, size: u32) -> Result<()> {
        let copy = s.copy.as_ref().context("no copy")?;
        self.bytes.resize(size as usize, 0);
        let (mut need, mut i) = (0, DXGI_OUTDUPL_POINTER_SHAPE_INFO::default());
        unsafe { copy.GetFramePointerShape(size, self.bytes.as_mut_ptr().cast(), &mut need, &mut i)? };
        let kind = match i.Type {
            t if t == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME.0 as u32 => Kind::Bits,
            t if t == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR.0 as u32 => Kind::Masked,
            _ => Kind::Color,
        };
        let Shape { w, h, over, turns } = shape(kind, i.Width, i.Height, i.Pitch, &self.bytes).context("it isn't all there")?;
        self.over = Some(picture(&s.device, w, h, &over)?);
        self.turns = turns.map(|t| picture(&s.device, w, h, &t)).transpose()?;
        self.size = (w, h);
        Ok(())
    }

    /// Draws it on `onto`, a copy of the screen.
    fn draw(&mut self, s: &Screen, onto: &hw::CardFrame) -> Result<()> {
        let Some(over) = self.over.as_ref().filter(|_| self.shown) else { return Ok(()) };
        if self.pen.is_none() {
            self.pen = Some(Pen::new(&s.device)?);
        }
        let pen = self.pen.as_ref().expect("just made");
        let (w, h) = (onto.width as f32, onto.height as f32);
        let (x, y) = (self.at.0 as f32, self.at.1 as f32);
        let across = |x: f32| x / w * 2.0 - 1.0;
        let down = |y: f32| 1.0 - y / h * 2.0;
        let place = [across(x), down(y), across(x + self.size.0 as f32), down(y + self.size.1 as f32)];
        let c = &s.context;
        unsafe {
            let mut target = None;
            s.device.CreateRenderTargetView(&onto.texture.0, None, Some(&mut target))?;
            // (The encoder has its own work for the same card on its own thread: not in the middle of this.)
            let alone: ID3D10Multithread = c.cast()?;
            alone.Enter();
            c.UpdateSubresource(&pen.place, 0, None, place.as_ptr().cast(), 0, 0);
            c.OMSetRenderTargets(Some(&[target]), None);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: w, Height: h, MinDepth: 0.0, MaxDepth: 1.0 }]));
            c.RSSetState(&pen.both_sides);
            c.IASetInputLayout(None);
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            c.VSSetShader(&pen.corners, None);
            c.PSSetShader(&pen.color, None);
            c.VSSetConstantBuffers(0, Some(&[Some(pen.place.clone())]));
            for (picture, how) in [(Some(over), &pen.over), (self.turns.as_ref(), &pen.turns)] {
                let Some(picture) = picture else { continue };
                let picture = [Some(picture.clone())];
                c.VSSetShaderResources(0, Some(&picture));
                c.PSSetShaderResources(0, Some(&picture));
                c.OMSetBlendState(how, None, u32::MAX);
                c.Draw(4, 0);
            }
            c.OMSetRenderTargets(None, None);
            alone.Leave();
        }
        Ok(())
    }
}

/// `bgra`, `w` by `h`, as a picture to draw with.
fn picture(d: &ID3D11Device, w: u32, h: u32, bgra: &[u8]) -> Result<ID3D11ShaderResourceView> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_IMMUTABLE,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        ..Default::default()
    };
    let data = D3D11_SUBRESOURCE_DATA { pSysMem: bgra.as_ptr().cast(), SysMemPitch: w * 4, SysMemSlicePitch: 0 };
    let (mut t, mut v) = (None, None);
    unsafe {
        d.CreateTexture2D(&desc, Some(&data), Some(&mut t))?;
        d.CreateShaderResourceView(t.as_ref().context("no texture")?, None, Some(&mut v))?;
    }
    v.context("no view of it")
}

// --- Capturing ----------------------------------------------------------------------------------

/// How long another desktop (one that asks for an administrator's password, the lock screen) may be up
/// before the capture counts as over.
const AWAY: Duration = Duration::from_secs(120);

/// Copying the screen stopped: the share finds its capture over and starts it again, by Windows' own.
fn over(why: &str) {
    warn!("video: copying the screen stopped ({why})");
    super::capture::copy_screens(false);
}

/// Captures the monitor into `slot`, its frames kept on the graphics card.
pub fn start(monitor: isize, fps: u32, slot: Arc<FrameSlot>) -> Result<CaptureHandle> {
    let mut screen = Screen::open(monitor)?;
    let mut copies = hw::Copies::new(&screen.device, &screen.context)?;
    // (As often as twice the frame rate: the share takes the newest each time it's due one.)
    let gap = Duration::from_secs_f64(0.5 / fps.max(1) as f64);
    let stop = Arc::new(AtomicBool::new(false));
    let (st, to) = (stop.clone(), slot.clone());
    let t = std::thread::Builder::new().name("pyr-screen-copy".into()).spawn(move || {
        let (mut pointer, mut last, mut lost) = (Pointer::default(), None::<Instant>, None::<Instant>);
        while !st.load(Ordering::Relaxed) {
            if let Some(since) = lost {
                match screen.again() {
                    Ok(()) => lost = None,
                    Err(e) if since.elapsed() > AWAY => return over(&format!("it can't be copied any more: {e:#}")),
                    Err(_) => std::thread::sleep(Duration::from_millis(200)),
                }
                continue;
            }
            // (Waited for here, not passed over: what changes meanwhile is all in the next one.)
            if let Some(wait) = last.and_then(|t| (t + gap).checked_duration_since(Instant::now())) {
                std::thread::sleep(wait);
            }
            match screen.next(100) {
                Ok(Next::Nothing) => {}
                Ok(Next::Lost) => lost = Some(Instant::now()),
                Err(e) => return over(&format!("{e:#}")),
                Ok(Next::Here(info, there)) => {
                    let moved = pointer.heard(&screen, &info);
                    if info.LastPresentTime != 0 || moved || last.is_none() {
                        last = Some(Instant::now());
                        match copies.copy(&there, screen.size.0, screen.size.1) {
                            Ok(f) => {
                                if let Err(e) = pointer.draw(&screen, &f) {
                                    debug!("video: the pointer isn't drawn: {e:#}");
                                }
                                to.put_captured(Captured::Card(f));
                            }
                            Err(e) => {
                                screen.done();
                                return over(&format!("the copy can't be kept: {e:#}"));
                            }
                        }
                    }
                    drop(there);
                    screen.done();
                }
            }
        }
    })?;
    let target = border::Target::Monitor(monitor);
    let ink = slot.ink().map(|(ink, share)| ink_overlay::InkOverlay::show(target, ink, share));
    info!("video: the screen's copied as the monitor shows it");
    Ok(CaptureHandle::thread(stop, t).of_monitor(monitor, slot.frame_round(target), ink))
}

// --- Counting -----------------------------------------------------------------------------------

/// How many new pictures a monitor shows in a second, counted for a moment on a thread of its own.
pub struct Count {
    told: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
}

/// How long it's counted for.
const COUNTS: Duration = Duration::from_millis(2000);
/// (Not counted yet, or it can't be.)
const NOT_YET: u32 = u32::MAX;
const CANT: u32 = u32::MAX - 1;

impl Count {
    pub fn start(monitor: isize) -> Count {
        let (told, stop) = (Arc::new(AtomicU32::new(NOT_YET)), Arc::new(AtomicBool::new(false)));
        let (t, st) = (told.clone(), stop.clone());
        let up = std::thread::Builder::new().name("pyr-screen-count".into()).spawn(move || {
            let n = match count(monitor, &st) {
                Ok(n) => n,
                Err(e) => {
                    debug!("video: the screen's pictures can't be counted: {e:#}");
                    CANT
                }
            };
            t.store(n, Ordering::Relaxed);
        });
        if up.is_err() {
            told.store(CANT, Ordering::Relaxed);
        }
        Count { told, stop }
    }

    /// Pictures a second, once it's known (`Some(None)`: it can't be).
    pub fn read(&self) -> Option<Option<u32>> {
        match self.told.load(Ordering::Relaxed) {
            NOT_YET => None,
            CANT => Some(None),
            n => Some(Some(n)),
        }
    }
}

impl Drop for Count {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn count(monitor: isize, stop: &AtomicBool) -> Result<u32> {
    let s = Screen::open(monitor)?;
    // (The first is the screen as it is, whenever that came.)
    if let Next::Here(..) = s.next(500)? {
        s.done();
    }
    let (start, mut n) = (Instant::now(), 0u32);
    while start.elapsed() < COUNTS && !stop.load(Ordering::Relaxed) {
        match s.next(50)? {
            Next::Here(info, _) => {
                if info.LastPresentTime != 0 {
                    n += info.AccumulatedFrames.max(1);
                }
                s.done();
            }
            Next::Nothing => {}
            Next::Lost => bail!("Windows took the copy back"),
        }
        std::thread::sleep(Duration::from_millis(3));
    }
    Ok((n as f64 / start.elapsed().as_secs_f64()).round() as u32)
}
