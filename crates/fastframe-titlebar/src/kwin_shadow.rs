//! The window's shadow on KDE Plasma, drawn by KWin.
//!
//! Without the system's frame a window also loses the shadow its decoration
//! drew. KWin takes one from the client through `org_kde_kwin_shadow`, as
//! Breeze's menus and Plasma's panels do: eight tiles around the window,
//! which KWin draws outside it. Other compositors lack the protocol, and
//! nothing happens there.

// The window's Wayland connection and surface are winit's, reached through
// their raw pointers.
#![allow(unsafe_code)]

use std::io::Write as _;
use std::os::fd::AsFd as _;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant, SystemTime};

use eframe::glow;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::protocol::wl_shm::{self, WlShm};
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop};
use wayland_protocols_plasma::shadow::client::org_kde_kwin_shadow::OrgKdeKwinShadow;
use wayland_protocols_plasma::shadow::client::org_kde_kwin_shadow_manager::OrgKdeKwinShadowManager;

use crate::breeze::{self, Frame};
use crate::shadow::{self, Extent};

/// What the window shows: no shadow, or the active or inactive one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Look {
    None,
    Active,
    Inactive,
}

/// The objects that keep KWin drawing the shadow.
struct Kwin {
    connection: Connection,
    queue: EventQueue<Ignore>,
    surface: WlSurface,
    manager: OrgKdeKwinShadowManager,
    shm: WlShm,
    look: Look,
    // Breeze's tiles, or none while KWin uses another decoration.
    tiles: Option<Tiles>,
    // A new shadow is needed although the look stayed: the tiles changed.
    stale: bool,
    // When the settings were last looked at, and the files' times then.
    checked: Instant,
    stamp: Vec<Option<SystemTime>>,
    // KWin reads a shadow's tiles once, when it is first committed, so each
    // change takes a new one. The one it replaced goes once the surface has
    // committed the change, a frame later.
    shadow: Option<OrgKdeKwinShadow>,
    retired: Option<OrgKdeKwinShadow>,
    // The tiles the retired shadow was made of, freed with it.
    retired_tiles: Option<Tiles>,
}

/// One set of tiles in shared memory, and how far they reach.
struct Tiles {
    extent: Extent,
    radius: f32,
    // The active tiles, then the inactive ones.
    buffers: Vec<WlBuffer>,
    pool: WlShmPool,
}

enum Slot {
    Untried,
    Missing,
    Ready(Box<Kwin>),
}

/// The window the slot was filled for, known by its GL context, and what
/// was found for it.
static SLOT: Mutex<(Weak<glow::Context>, Slot)> = Mutex::new((Weak::new(), Slot::Untried));

/// Gives `frame`'s window the shadow `look` asks for. The first call that
/// wants one connects to KWin; without its protocol, or off Wayland, every
/// call does nothing. While KWin draws a shadow, returns Breeze's corner
/// radius in points.
pub(crate) fn show(frame: &eframe::Frame, look: Look) -> Option<f32> {
    let mut guard = SLOT.lock().ok()?;
    let (window, slot) = &mut *guard;
    // An app may close its window and make another (fastframe-shell does to
    // change the decorations), with a GL context and a surface of its own.
    // The old surface is gone, so start over. The Weak keeps the old
    // context's address from being reused.
    // Without Glow (under wgpu) there is no GL context to tell windows apart,
    // nor a way to round the corners, so no shadow.
    let gl = Arc::downgrade(frame.gl()?);
    if !window.ptr_eq(&gl) {
        *window = gl;
        *slot = Slot::Untried;
    }
    if matches!(*slot, Slot::Untried) {
        if look == Look::None {
            return None;
        }
        *slot = Kwin::connect(frame).map_or(Slot::Missing, |kwin| Slot::Ready(Box::new(kwin)));
    }
    let Slot::Ready(kwin) = slot else {
        return None;
    };
    kwin.show(look)
}

/// The settings files read, each over Plasma's defaults for it, as KDE's
/// configuration layers them.
const FILES: [&str; 4] = ["kwinrc", "breezerc", "kdeglobals", "kcmfonts"];

fn paths(name: &str) -> Vec<PathBuf> {
    directories::BaseDirs::new().map_or_else(Vec::new, |dirs| {
        let config = dirs.config_dir();
        vec![config.join("kdedefaults").join(name), config.join(name)]
    })
}

/// Breeze's frame from the user's settings, or none when KWin decorates
/// windows with something else.
fn breeze() -> Option<Frame> {
    let read = |name: &str| {
        paths(name)
            .iter()
            .filter_map(|path| std::fs::read_to_string(path).ok())
            .collect::<Vec<_>>()
            .join("\n")
    };
    breeze::is_breeze(&read("kwinrc"))
        .then(|| Frame::from_settings(&read("breezerc"), &read("kdeglobals"), &read("kcmfonts")))
}

/// When each settings file last changed, to notice an edit.
fn stamp() -> Vec<Option<SystemTime>> {
    FILES
        .iter()
        .flat_map(|name| paths(name))
        .map(|path| {
            std::fs::metadata(path)
                .and_then(|meta| meta.modified())
                .ok()
        })
        .collect()
}

impl Kwin {
    fn connect(frame: &eframe::Frame) -> Option<Self> {
        let RawDisplayHandle::Wayland(display) = frame.display_handle().ok()?.as_raw() else {
            return None;
        };
        let RawWindowHandle::Wayland(window) = frame.window_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: winit's wl_display stays open while its event loop runs,
        // which outlasts every frame, and a connection made from it leaves
        // it open when dropped.
        let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
        let connection = Connection::from_backend(backend);
        // SAFETY: the pointer is the window's own wl_surface, alive with it.
        let id =
            unsafe { ObjectId::from_ptr(WlSurface::interface(), window.surface.as_ptr().cast()) }
                .ok()?;
        let surface = WlSurface::from_id(&connection, id).ok()?;
        // A queue of its own, so winit's never sees these objects' events.
        let (globals, queue) = registry_queue_init::<Ignore>(&connection).ok()?;
        let handle = queue.handle();
        let manager: OrgKdeKwinShadowManager = globals.bind(&handle, 1..=2, ()).ok()?;
        let shm: WlShm = globals.bind(&handle, 1..=1, ()).ok()?;
        let stamp = stamp();
        let tiles = breeze().and_then(|breeze| Tiles::upload(&breeze, &shm, &handle));
        Some(Self {
            connection,
            queue,
            surface,
            manager,
            shm,
            look: Look::None,
            tiles,
            stale: false,
            checked: Instant::now(),
            stamp,
            shadow: None,
            retired: None,
            retired_tiles: None,
        })
    }

    /// Reads the settings again once a second when one of the files
    /// changed, so the shadow follows a new colour scheme, shadow or
    /// decoration while the window is open.
    // shortcut: checked only while the window repaints, so an idle window
    // takes the change on its next frame; watch the files if that shows.
    fn reload(&mut self) {
        if self.checked.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.checked = Instant::now();
        let stamp = stamp();
        if stamp == self.stamp {
            return;
        }
        self.stamp = stamp;
        let handle = self.queue.handle();
        let tiles = breeze().and_then(|breeze| Tiles::upload(&breeze, &self.shm, &handle));
        self.retired_tiles = std::mem::replace(&mut self.tiles, tiles);
        self.stale = true;
    }

    /// Sets the shadow on the window's surface, or takes it off, and
    /// returns Breeze's corner radius while there is one. Either lands with
    /// the surface's next commit, which eframe makes as it draws the frame
    /// this is called in.
    fn show(&mut self, look: Look) -> Option<f32> {
        // What the last frame replaced; the surface has committed since.
        let retired = self.retired.take();
        let retired_tiles = self.retired_tiles.take();
        self.reload();
        let look = if self.tiles.is_some() {
            look
        } else {
            Look::None
        };
        if look != self.look || self.stale {
            let next = self.tiles.as_ref().and_then(|tiles| {
                let buffers = match look {
                    Look::None => None,
                    Look::Active => tiles.buffers.get(..8),
                    Look::Inactive => tiles.buffers.get(8..),
                }?;
                Some(self.create(buffers, tiles.extent))
            });
            if next.is_none() {
                self.manager.unset(&self.surface);
            }
            self.retired = std::mem::replace(&mut self.shadow, next);
            self.look = look;
            self.stale = false;
        }
        if let Some(old) = retired
            && old.version() >= 2
        {
            old.destroy();
        }
        drop(retired_tiles);
        let _ = self.connection.flush();
        let _ = self.queue.dispatch_pending(&mut Ignore);
        let tiles = self.tiles.as_ref().filter(|_| look != Look::None)?;
        Some(tiles.radius)
    }

    /// A shadow of these eight tiles, reaching `extent` past the window,
    /// committed to the surface.
    fn create(&self, tiles: &[WlBuffer], extent: Extent) -> OrgKdeKwinShadow {
        let shadow = self.manager.create(&self.surface, &self.queue.handle(), ());
        if let [
            left,
            top_left,
            top,
            top_right,
            right,
            bottom_right,
            bottom,
            bottom_left,
        ] = tiles
        {
            shadow.attach_left(left);
            shadow.attach_top_left(top_left);
            shadow.attach_top(top);
            shadow.attach_top_right(top_right);
            shadow.attach_right(right);
            shadow.attach_bottom_right(bottom_right);
            shadow.attach_bottom(bottom);
            shadow.attach_bottom_left(bottom_left);
        }
        let Extent {
            spread,
            top,
            bottom,
            ..
        } = extent;
        shadow.set_left_offset(f64::from(spread));
        shadow.set_top_offset(f64::from(top));
        shadow.set_right_offset(f64::from(spread));
        shadow.set_bottom_offset(f64::from(bottom));
        shadow.commit();
        shadow
    }
}

/// Once its window is gone: frees what this made on KWin's side. The
/// surface went with the window, so nothing is sent for it.
impl Drop for Kwin {
    fn drop(&mut self) {
        for shadow in [self.shadow.take(), self.retired.take()]
            .into_iter()
            .flatten()
            .filter(|shadow| shadow.version() >= 2)
        {
            shadow.destroy();
        }
        self.tiles = None;
        self.retired_tiles = None;
        if self.manager.version() >= 2 {
            self.manager.destroy();
        }
        let _ = self.connection.flush();
    }
}

impl Drop for Tiles {
    fn drop(&mut self) {
        for buffer in &self.buffers {
            buffer.destroy();
        }
        self.pool.destroy();
    }
}

impl Tiles {
    /// Copies the active and the inactive tiles into shared memory, one buffer
    /// each.
    fn upload(breeze: &Frame, shm: &WlShm, handle: &QueueHandle<Ignore>) -> Option<Self> {
        let tiles: Vec<_> = [true, false]
            .into_iter()
            .flat_map(|active| shadow::tiles(breeze, active))
            .collect();
        let mut bytes = Vec::new();
        for tile in &tiles {
            // Premultiplied ARGB8888, little-endian: blue, green, red, alpha.
            bytes.extend(tile.pixels.iter().flat_map(|&[r, g, b, a]| [b, g, r, a]));
        }
        let mut file = tempfile::tempfile().ok()?;
        file.write_all(&bytes).ok()?;
        let pool = shm.create_pool(file.as_fd(), i32::try_from(bytes.len()).ok()?, handle, ());
        let mut offset = 0;
        let mut buffers = Vec::with_capacity(tiles.len());
        for tile in &tiles {
            let width = i32::try_from(tile.width).ok()?;
            let height = i32::try_from(tile.height).ok()?;
            buffers.push(pool.create_buffer(
                offset,
                width,
                height,
                width * 4,
                wl_shm::Format::Argb8888,
                handle,
                (),
            ));
            offset += width * height * 4;
        }
        Some(Self {
            extent: Extent::of(breeze),
            radius: breeze.radius,
            buffers,
            pool,
        })
    }
}

/// The state behind the queue: none of these objects' events matter.
struct Ignore;

impl Dispatch<WlRegistry, GlobalListContents> for Ignore {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Ignore: ignore WlShm);
delegate_noop!(Ignore: WlShmPool);
delegate_noop!(Ignore: ignore WlBuffer);
delegate_noop!(Ignore: OrgKdeKwinShadowManager);
delegate_noop!(Ignore: OrgKdeKwinShadow);
