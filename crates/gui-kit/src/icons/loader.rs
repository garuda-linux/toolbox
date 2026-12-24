//! Renders the desktop theme's SVG files and the apps' pictures on a
//! worker thread. `egui_extras` renders an SVG inside the frame that first
//! draws it, at every new size, and both are outside files of any shape.

#[cfg(test)]
mod tests;

use core::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, OnceLock};
use std::{fmt, panic};

use egui::load::{Bytes, BytesPoll, ImageLoadResult, ImageLoader, ImagePoll, LoadError, SizeHint};
use egui::{ColorImage, Context, ImageFit, ImageSize, TextStyle, Vec2, vec2};
use parking_lot::Mutex;

use super::cache::SizedCache;
use super::picture;

/// Where [`super::Icon::image`] puts a theme's file. The bundled glyphs
/// have their own prefix and render inside the frame in
/// [`super::svg::SvgLoader`]: they are small, ours, and must show in the
/// first frame.
pub(super) const THEME_URI: &str = "bytes://icons/theme/";

enum Slot {
    Rendering,
    Done {
        // toolbox-lint: allow(string-error) egui's `LoadError::Loading` takes a `String`.
        result: Result<Arc<ColorImage>, String>,
        used: u64,
    },
}

#[derive(Default)]
struct State {
    pass: u64,
    slots: SizedCache<Slot>,
}

enum Source {
    /// A theme file, already in egui's bytes.
    Theme(Bytes),
    /// An app's picture, which the worker reads.
    Picture(PathBuf),
}

struct Job {
    uri: String,
    size: SizeHint,
    source: Source,
    ctx: Context,
}

#[derive(Default)]
pub struct ThemeLoader {
    state: Arc<Mutex<State>>,
    worker: OnceLock<Sender<Job>>,
}

impl fmt::Debug for ThemeLoader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ThemeLoader")
            .field("worker", &self.worker)
            .finish_non_exhaustive()
    }
}

impl ThemeLoader {
    pub const ID: &'static str = egui::generate_loader_id!(ThemeLoader);

    fn send(&self, job: Job) {
        let worker = self.worker.get_or_init(|| spawn(Arc::clone(&self.state)));
        if let Err(failed) = worker.send(job) {
            self.state.lock().slots.insert(
                &failed.0.uri,
                failed.0.size,
                Slot::Done {
                    result: Err("the icon worker stopped".to_owned()),
                    used: 0,
                },
            );
        }
    }
}

impl ImageLoader for ThemeLoader {
    fn id(&self) -> &str {
        Self::ID
    }

    fn load(&self, ctx: &Context, uri: &str, size_hint: SizeHint) -> ImageLoadResult {
        let picture = picture::path_of(uri);
        if picture.is_none() && !uri.starts_with(THEME_URI) {
            return Err(LoadError::NotSupported);
        }

        {
            let mut state = self.state.lock();
            let pass = state.pass;
            match state.slots.get_mut(uri, size_hint) {
                Some(Slot::Rendering) => return Ok(ImagePoll::Pending { size: None }),
                Some(Slot::Done { result, used }) => {
                    *used = pass;
                    return match result {
                        Ok(image) => Ok(ImagePoll::Ready {
                            image: Arc::clone(image),
                        }),
                        Err(error) => Err(LoadError::Loading(error.clone())),
                    };
                }
                None => {}
            }
        }

        let source = match picture {
            Some(path) => Source::Picture(path.to_path_buf()),
            None => match ctx.try_load_bytes(uri)? {
                BytesPoll::Ready {
                    bytes,
                    size: _,
                    mime: _,
                } => Source::Theme(bytes),
                BytesPoll::Pending { size } => return Ok(ImagePoll::Pending { size }),
            },
        };

        self.state
            .lock()
            .slots
            .insert(uri, size_hint, Slot::Rendering);
        self.send(Job {
            uri: uri.to_owned(),
            size: size_hint,
            source,
            ctx: ctx.clone(),
        });
        Ok(ImagePoll::Pending { size: None })
    }

    fn forget(&self, uri: &str) {
        self.state.lock().slots.forget(uri);
    }

    fn forget_all(&self) {
        self.state.lock().slots.clear();
    }

    fn end_pass(&self, pass_index: u64) {
        let mut state = self.state.lock();
        state.pass = pass_index;
        state.slots.end_pass(pass_index, |slot| match slot {
            Slot::Rendering => None,
            Slot::Done { used, result: _ } => Some(*used),
        });
    }

    fn byte_size(&self) -> usize {
        self.state
            .lock()
            .slots
            .entries()
            .map(|slot| match slot {
                Slot::Done {
                    result: Ok(image),
                    used: _,
                } => size_of_val(image.pixels()),
                Slot::Done { result: _, used: _ } | Slot::Rendering => 0,
            })
            .sum()
    }

    fn has_pending(&self) -> bool {
        self.state
            .lock()
            .slots
            .entries()
            .any(|slot| matches!(slot, Slot::Rendering))
    }
}

/// Starts rendering the theme in use at the sizes the widgets draw it.
///
/// The frames after a theme change then rarely show an empty icon. A size
/// missed here still renders on the worker, one frame later.
pub fn warm(ctx: &Context) {
    let Some(theme) = super::theme_in_use(ctx) else {
        return;
    };

    let body = TextStyle::Body.resolve(&ctx.global_style());
    let line = ctx.fonts_mut(|fonts| fonts.row_height(&body));
    let points = [
        line + crate::ui_ext::ICON_OVER_TEXT,
        crate::widgets::buttons::GLYPH,
        crate::widgets::buttons::SMALL_GLYPH,
        crate::widgets::removable::GLYPH,
    ];

    for file in theme.files.values() {
        ctx.include_bytes(file.uri.clone(), Arc::clone(&file.svg));
        for edge in points {
            let size = ImageSize {
                maintain_aspect_ratio: true,
                max_size: Vec2::INFINITY,
                fit: ImageFit::Exact(vec2(edge, edge)),
            };

            let hint = size.hint(Vec2::INFINITY, ctx.pixels_per_point());
            if let Err(error) = ctx.try_load_image(&file.uri, hint) {
                tracing::debug!("cannot warm {}: {error}", file.uri);
            }
        }
    }
}

/// One thread renders every file, so a theme change renders one icon
/// after the other instead of all at once.
fn spawn(state: Arc<Mutex<State>>) -> Sender<Job> {
    // toolbox-lint: allow(unbounded-channel) `load` sends inside the frame, one job for each URI and size as it marks the slot first.
    let (sender, jobs) = mpsc::channel::<Job>();
    let started = std::thread::Builder::new()
        .name("theme-icons".to_owned())
        .spawn(move || {
            let options = super::svg::options();
            for Job {
                uri,
                size,
                source,
                ctx,
            } in jobs
            {
                let result = unless_panicked(|| match &source {
                    Source::Theme(bytes) => {
                        egui_extras::image::load_svg_bytes_with_size(bytes, size, &options)
                    }
                    Source::Picture(path) => {
                        picture::decode(path, size, &options).map_err(|error| error_chain(&error))
                    }
                })
                .map(Arc::new);

                if let Err(error) = &result {
                    tracing::info!("{uri} cannot be drawn: {error}");
                }

                let mut state = state.lock();
                let used = state.pass;
                state.slots.insert(&uri, size, Slot::Done { result, used });
                drop(state);
                ctx.request_repaint();
            }
        });

    if let Err(error) = started {
        tracing::warn!("cannot start the icon worker: {error}");
    }

    sender
}

// toolbox-lint: allow(string-error) egui_extras fails with a `String`, which `LoadError::Loading` takes.
fn unless_panicked<T>(decode: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    // toolbox-lint: allow(catch-unwind) A decoder that panics on an outside file fails that file alone, and the worker goes on with the next.
    panic::catch_unwind(AssertUnwindSafe(decode))
        .unwrap_or_else(|_panic| Err("the decoder stopped unexpectedly".to_owned()))
}

/// The error and its sources in one line, as egui's `LoadError` holds text.
fn error_chain(error: &dyn core::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }

    text
}
