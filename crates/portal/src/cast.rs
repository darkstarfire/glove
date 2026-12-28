//! The PipeWire side of a shared screen: a video node with the picture, which the app reads.
//! `BGRx` in shared memory (MemFd), without DMA-BUF. The pictures come from the compositor
//! (`screen.rs`), only when the monitor changes.

use std::cell::Cell;
use std::io::Cursor;
use std::os::fd::{AsRawFd, RawFd};
use std::rc::Rc;
use std::time::{Duration, Instant};

use pipewire as pw;
use pw::properties::properties;
use pw::spa;
use spa::param::format::{FormatProperties, MediaSubtype, MediaType};
use spa::param::video::{VideoFormat, VideoInfoRaw};
use spa::param::ParamType;
use spa::pod::{serialize::PodSerializer, ChoiceValue, Object, Pod, Property, PropertyFlags, Value};
use spa::support::system::IoFlags;
use spa::utils::{Choice, ChoiceEnum, ChoiceFlags, Direction, Fraction, Rectangle, SpaTypes};
use pw::stream::{StreamFlags, StreamState};

use crate::screen::{Place, Screen};

/// The most pictures in a second that the compositor makes.
const FPS: u32 = 30;
/// How long PipeWire has to take the node in.
const READY: Duration = Duration::from_secs(5);
/// How often a picture that found no free buffer is tried again.
const AGAIN: Duration = Duration::from_millis(100);

/// A node that is up. Dropping it takes the node out.
pub struct Cast(pw::channel::Sender<()>);

impl Drop for Cast {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

impl Cast {
    /// Puts up a node with the pictures of `monitor`. Its number, and the place of the
    /// monitor, come by the channel, which closes without them if it did not work out.
    /// `ended` is called when it goes away on its own (PipeWire stopped, or the monitor went
    /// away), not when the `Cast` is dropped.
    pub fn start(monitor: String, cursor: bool, ended: impl FnOnce() + Send + 'static) -> (Self, async_channel::Receiver<(u32, Place)>) {
        let (stop, stopped) = pw::channel::channel();
        let (ready, node) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let done = match Screen::open(&monitor, cursor) {
                Ok(screen) => run(screen, stopped, ready).map_err(|e| format!("PipeWire: {e}")),
                Err(e) => Err(format!("o monitor {monitor}: {e}")),
            };
            if let Err(e) = &done {
                eprintln!("glove-portal: {e}");
            }
            if done != Ok(true) {
                ended();
            }
        });
        (Self(stop), node)
    }
}

/// Serves the node until it is told to stop (`true`), or PipeWire or the compositor goes away
/// (`false`).
fn run(screen: Screen, stopped: pw::channel::Receiver<()>, ready: async_channel::Sender<(u32, Place)>) -> Result<bool, pw::Error> {
    pw::init();
    let main = pw::main_loop::MainLoopRc::new(None)?;
    let context = pw::context::ContextRc::new(&main, None)?;
    let core = context.connect_rc(None)?;
    let asked = Rc::new(Cell::new(false));
    let place = screen.place;
    let screen = Rc::new(screen);
    // The app does not have the last picture yet.
    let owed = Rc::new(Cell::new(false));

    let _stop = stopped.attach(main.loop_(), {
        let (main, asked) = (main.clone(), asked.clone());
        move |()| {
            asked.set(true);
            main.quit();
        }
    });
    let _core = core
        .add_listener_local()
        .error({
            let main = main.clone();
            move |id, _, _, message| {
                if id == pw::core::PW_ID_CORE {
                    eprintln!("glove-portal: PipeWire: {message}");
                    main.quit();
                }
            }
        })
        .register();

    let stream = pw::stream::StreamRc::new(
        core.clone(),
        "glove-screen-cast",
        properties! {
            *pw::keys::MEDIA_CLASS => "Video/Source",
            *pw::keys::MEDIA_ROLE => "Screen",
            *pw::keys::NODE_NAME => "glove-screen-cast",
            *pw::keys::NODE_DESCRIPTION => "Glove",
        },
    )?;
    let up = Rc::new(Cell::new(false));
    let _listener = stream
        .add_local_listener_with_user_data(())
        .state_changed({
            let (main, up, owed) = (main.clone(), up.clone(), owed.clone());
            move |stream, _, old, new| match new {
                StreamState::Paused if !up.replace(true) => {
                    let _ = ready.try_send((stream.node_id(), place));
                }
                // An app began to read: the screen as it is, even if nothing moves.
                StreamState::Streaming => owed.set(true),
                StreamState::Error(e) => {
                    eprintln!("glove-portal: PipeWire: {e}");
                    main.quit();
                }
                StreamState::Unconnected if old != StreamState::Unconnected => main.quit(),
                _ => {}
            }
        })
        .param_changed(|stream, _, id, param| {
            // The format was agreed on: the buffers for it.
            let mut info = VideoInfoRaw::new();
            if id != ParamType::Format.as_raw() || !param.is_some_and(|p| info.parse(p).is_ok()) {
                return;
            }
            let bytes = pod(buffers(info.size().width, info.size().height));
            if let Some(p) = Pod::from_bytes(&bytes) {
                let _ = stream.update_params(&mut [p]);
            }
        })
        .process({
            let (screen, owed) = (screen.clone(), owed.clone());
            move |stream, _| {
                let Some(picture) = screen.picture().filter(|_| owed.get()) else { return };
                let Some(mut buffer) = stream.dequeue_buffer() else { return };
                let Some(data) = buffer.datas_mut().first_mut() else { return };
                let out = data.data().and_then(|d| d.get_mut(..picture.len()));
                let size = out.map_or(0, |out| {
                    out.copy_from_slice(picture);
                    owed.set(false);
                    picture.len()
                });
                let chunk = data.chunk_mut();
                *chunk.offset_mut() = 0;
                *chunk.stride_mut() = (place.pixels.0 * 4) as i32;
                *chunk.size_mut() = size as u32;
            }
        })
        .register()?;

    let offer = pod(format(place.pixels.0, place.pixels.1));
    let mut params: Vec<&Pod> = Pod::from_bytes(&offer).into_iter().collect();
    // Glove sets the pace (DRIVER): a screen has pictures when it changes, not when read.
    stream.connect(Direction::Output, None, StreamFlags::DRIVER | StreamFlags::MAP_BUFFERS, &mut params)?;

    let _pictures = main.loop_().add_io(Socket(screen.clone()), IoFlags::IN | IoFlags::HUP | IoFlags::ERR, {
        let (main, stream, owed) = (main.clone(), stream.clone(), owed.clone());
        move |s| match s.0.read() {
            Ok(true) => {
                owed.set(true);
                if stream.state() == StreamState::Streaming {
                    let _ = stream.trigger_process();
                }
            }
            Ok(false) => {}
            // The monitor went away or changed, or Glove ended.
            Err(_) => main.quit(),
        }
    });

    let since = Instant::now();
    let timer = main.loop_().add_timer({
        let (main, stream) = (main.clone(), stream.clone());
        move |_| {
            if !up.get() && since.elapsed() > READY {
                eprintln!("glove-portal: PipeWire: sem resposta");
                main.quit();
            } else if owed.get() && stream.state() == StreamState::Streaming {
                let _ = stream.trigger_process();
            }
        }
    });
    let _ = timer.update_timer(Some(AGAIN), Some(AGAIN));
    main.run();
    let _ = stream.disconnect();
    Ok(asked.get())
}

/// The socket of the compositor, in the event loop.
struct Socket(Rc<Screen>);

impl AsRawFd for Socket {
    fn as_raw_fd(&self) -> RawFd {
        self.0.fd()
    }
}

fn pod(o: Object) -> Vec<u8> {
    PodSerializer::serialize(Cursor::new(Vec::new()), &Value::Object(o)).map(|(c, _)| c.into_inner()).unwrap_or_default()
}

/// What the node offers: this size only, a new picture whenever there is one (rate 0).
fn format(width: u32, height: u32) -> Object {
    spa::pod::object!(
        SpaTypes::ObjectParamFormat,
        ParamType::EnumFormat,
        spa::pod::property!(FormatProperties::MediaType, Id, MediaType::Video),
        spa::pod::property!(FormatProperties::MediaSubtype, Id, MediaSubtype::Raw),
        spa::pod::property!(FormatProperties::VideoFormat, Id, VideoFormat::BGRx),
        spa::pod::property!(FormatProperties::VideoSize, Rectangle, Rectangle { width, height }),
        spa::pod::property!(FormatProperties::VideoFramerate, Fraction, Fraction { num: 0, denom: 1 }),
        spa::pod::property!(
            FormatProperties::VideoMaxFramerate,
            Choice,
            Range,
            Fraction,
            Fraction { num: FPS, denom: 1 },
            Fraction { num: 1, denom: 1 },
            Fraction { num: FPS, denom: 1 }
        ),
    )
}

fn buffers(width: u32, height: u32) -> Object {
    let int = |key, v: u32| Property { key, flags: PropertyFlags::empty(), value: Value::Int(v as i32) };
    let choice = |key, c| Property { key, flags: PropertyFlags::empty(), value: Value::Choice(ChoiceValue::Int(Choice(ChoiceFlags::empty(), c))) };
    let memfd = 1 << spa::buffer::DataType::MemFd.as_raw();
    Object {
        type_: SpaTypes::ObjectParamBuffers.as_raw(),
        id: ParamType::Buffers.as_raw(),
        properties: vec![
            choice(spa::sys::SPA_PARAM_BUFFERS_buffers, ChoiceEnum::Range { default: 4, min: 2, max: 8 }),
            int(spa::sys::SPA_PARAM_BUFFERS_blocks, 1),
            int(spa::sys::SPA_PARAM_BUFFERS_size, width * height * 4),
            int(spa::sys::SPA_PARAM_BUFFERS_stride, width * 4),
            choice(spa::sys::SPA_PARAM_BUFFERS_dataType, ChoiceEnum::Flags { default: memfd, flags: vec![memfd] }),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_offer_is_well_formed() {
        assert!(Pod::from_bytes(&pod(format(1920, 1080))).is_some());
        assert!(Pod::from_bytes(&pod(buffers(1920, 1080))).is_some());
    }
}
