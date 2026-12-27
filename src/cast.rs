//! A moving picture for other programs, such as OBS or a video call: one PipeWire stream per thing that is shared.

use std::{
    cell::RefCell,
    error::Error,
    io::Cursor,
    os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd},
    ptr,
    rc::Rc,
    slice,
    time::Duration,
};

use pipewire::{
    self as pw,
    context::ContextRc,
    core::{CoreRc, Listener as CoreListener},
    main_loop::MainLoopRc,
    properties::properties,
    spa::{
        param::{
            ParamType,
            format::{FormatProperties, MediaSubtype, MediaType},
            video::{VideoFormat, VideoInfoRaw},
        },
        pod::{ChoiceValue, Object, Pod, PodPropFlags, Property, PropertyFlags, Value, deserialize::PodDeserializer, serialize::PodSerializer},
        sys as spa_sys,
        utils::{Choice, ChoiceEnum, ChoiceFlags, Direction, Fraction, Id, Rectangle as SpaRectangle, SpaTypes},
    },
    stream::{StreamFlags, StreamListener, StreamRc, StreamState},
    sys as pw_sys,
};
use smithay::{
    backend::{
        allocator::{
            Allocator, Buffer as _, Fourcc, Modifier,
            dmabuf::{AsDmabuf, Dmabuf},
            gbm::GbmAllocator,
        },
        drm::DrmDeviceFd,
        renderer::{Bind, damage::OutputDamageTracker, gles::GlesRenderer},
    },
    reexports::calloop::{Interest, LoopHandle, Mode, PostAction, RegistrationToken, channel::Sender, generic::Generic},
    utils::{Physical, Size, Transform},
};
use tracing::{debug, warn};

use crate::{render::{BACKGROUND, Final, paint}, state::Rune, text::color};

pub enum Event {
    /// Programs can find the stream under this number.
    Ready(u64, u32),
    /// Somebody started to watch.
    Watched,
    /// The stream is over.
    Ended(u64),
    /// The connection to PipeWire is gone, and every stream with it.
    Lost,
}

/// The connection all streams go through.
pub struct PipeWire {
    // in this order: what is listening goes before what it listens to
    _listener: CoreListener,
    core: CoreRc,
    _context: ContextRc,
    source: RegistrationToken,
}

struct LoopFd(MainLoopRc);

impl AsFd for LoopFd {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.loop_().fd()
    }
}

impl PipeWire {
    pub fn connect(handle: &LoopHandle<'static, Rune>, out: Sender<Event>) -> Result<Self, Box<dyn Error>> {
        pw::init();
        let main = MainLoopRc::new(None)?;
        let context = ContextRc::new(&main, None)?;
        let core = context.connect_rc(None)?;
        let listener = core.add_listener_local().error(move |id, _, code, text| {
            warn!("PipeWire: {text} ({code})");
            // the server itself has gone
            if id == pw::core::PW_ID_CORE && code == -libc::EPIPE {
                let _ = out.send(Event::Lost);
            }
        }).register();
        let source = handle.insert_source(Generic::new(LoopFd(main), Interest::READ, Mode::Level), |_, main, _| {
            main.0.loop_().iterate(pw::loop_::Timeout::Finite(Duration::ZERO));
            Ok(PostAction::Continue)
        }).map_err(|err| err.error)?;
        Ok(Self { _listener: listener, core, _context: context, source })
    }

    pub fn close(self, handle: &LoopHandle<'static, Rune>) {
        handle.remove(self.source);
    }
}

/// Where the pictures are made. Without a card that can share its memory, they are copied.
pub struct Gpu {
    pub allocator: GbmAllocator<DrmDeviceFd>,
    pub modifiers: Vec<Modifier>,
}

/// What a buffer of the stream holds.
enum Buffer {
    Gpu(Dmabuf),
    Memory(Memory),
}

struct Memory {
    file: OwnedFd,
    at: *mut u8,
    len: usize,
}

impl Memory {
    fn new(len: usize) -> std::io::Result<Self> {
        // SAFETY: plain calls, each checked; the file and the mapping belong to this value alone
        unsafe {
            let fd = libc::memfd_create(c"runewm-cast".as_ptr(), libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING);
            if fd < 0 {
                return Err(std::io::Error::last_os_error());
            }
            let file = OwnedFd::from_raw_fd(fd);
            if libc::ftruncate(fd, len as libc::off_t) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            // the other side must not be able to pull it from under us
            libc::fcntl(fd, libc::F_ADD_SEALS, libc::F_SEAL_SHRINK | libc::F_SEAL_GROW | libc::F_SEAL_SEAL);
            let at = libc::mmap(ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0);
            if at == libc::MAP_FAILED {
                return Err(std::io::Error::last_os_error());
            }
            Ok(Self { file, at: at.cast(), len })
        }
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        // SAFETY: mapped in `new` with this length, and nobody else has the address
        unsafe { libc::munmap(self.at.cast(), self.len) };
    }
}

struct Shared {
    size: Size<i32, Physical>,
    /// thousandths of a hertz
    refresh: i32,
    gpu: Option<Gpu>,
    /// what both sides settled on: the size, and the layout in the card's memory if that is where it is
    agreed: Option<(Size<i32, Physical>, Option<Modifier>)>,
    watched: bool,
    /// the shortest time between two frames the other side wants
    apart: Duration,
    /// buffers the card isn't done with
    drawing: Vec<*mut pw_sys::pw_buffer>,
}

impl Shared {
    fn dmabuf(&mut self, size: Size<i32, Physical>, modifiers: &[Modifier]) -> Option<Dmabuf> {
        let gpu = self.gpu.as_mut()?;
        let buffer = gpu.allocator.create_buffer(size.w as u32, size.h as u32, Fourcc::Xrgb8888, modifiers);
        match buffer.map(|b| b.export()) {
            Ok(Ok(dmabuf)) => Some(dmabuf),
            Ok(Err(err)) => { warn!("a picture can't be shared from the card: {err}"); None }
            Err(err) => { warn!("no room on the card for a shared picture: {err}"); None }
        }
    }

    /// Everything we can send, the best first.
    fn offers(&self) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        if let Some(gpu) = &self.gpu {
            out.push(format(self.size, self.refresh, Some((&gpu.modifiers, false))));
        }
        out.push(format(self.size, self.refresh, None));
        out
    }
}

pub struct Cast {
    pub id: u64,
    // before the stream, which must not be gone while something listens to it
    _listener: StreamListener<()>,
    stream: StreamRc,
    shared: Rc<RefCell<Shared>>,
    damage: OutputDamageTracker,
    /// something changed that nobody has seen yet
    dirty: bool,
    last: Duration,
}

impl Drop for Cast {
    fn drop(&mut self) {
        // gives the buffers back while we still hear of it
        let _ = self.stream.disconnect();
    }
}

impl Cast {
    pub fn new(pipewire: &PipeWire, id: u64, size: Size<i32, Physical>, refresh: i32, gpu: Option<Gpu>, out: Sender<Event>) -> Result<Self, Box<dyn Error>> {
        let shared = Rc::new(RefCell::new(Shared {
            size, refresh, gpu, agreed: None, watched: false, apart: Duration::ZERO, drawing: Vec::new(),
        }));
        let stream = StreamRc::new(pipewire.core.clone(), "runewm-cast", properties! {
            *pw::keys::MEDIA_CLASS => "Video/Source",
            *pw::keys::NODE_DESCRIPTION => "RuneWM screen",
        })?;

        let told = RefCell::new(false);
        let (state, format_state, add_state, remove_state) = (shared.clone(), shared.clone(), shared.clone(), shared.clone());
        let listener = stream.add_local_listener_with_user_data(())
            .state_changed(move |stream, (), old, new| {
                debug!("cast {id}: {old:?} -> {new:?}");
                let watched = new == StreamState::Streaming;
                state.borrow_mut().watched = watched;
                let event = match new {
                    StreamState::Paused if !told.replace(true) => Event::Ready(id, stream.node_id()),
                    StreamState::Streaming => Event::Watched,
                    StreamState::Error(why) => {
                        warn!("sharing stopped: {why}");
                        Event::Ended(id)
                    }
                    StreamState::Unconnected => Event::Ended(id),
                    _ => return,
                };
                let _ = out.send(event);
            })
            .param_changed(move |stream, (), kind, param| {
                if kind == ParamType::Format.as_raw() {
                    let answer = settle(&format_state, param);
                    let mut pods: Vec<&Pod> = answer.iter().filter_map(|bytes| Pod::from_bytes(bytes)).collect();
                    if !pods.is_empty() && let Err(err) = stream.update_params(&mut pods) {
                        warn!("the picture format was not taken: {err}");
                    }
                }
            })
            .add_buffer(move |_, (), buffer| {
                // SAFETY: PipeWire gives a valid buffer, ours to fill in until it is removed
                unsafe { fill(&mut add_state.borrow_mut(), buffer) }
            })
            .remove_buffer(move |_, (), buffer| {
                remove_state.borrow_mut().drawing.retain(|b| *b != buffer);
                // SAFETY: only `fill` puts something there, and it is taken out just once
                unsafe {
                    let ours = ptr::replace(&raw mut (*buffer).user_data, ptr::null_mut()).cast::<Buffer>();
                    if !ours.is_null() {
                        drop(Box::from_raw(ours));
                    }
                }
            })
            .register()?;

        let offers = shared.borrow().offers();
        let mut pods: Vec<&Pod> = offers.iter().filter_map(|bytes| Pod::from_bytes(bytes)).collect();
        stream.connect(Direction::Output, None, StreamFlags::DRIVER | StreamFlags::ALLOC_BUFFERS, &mut pods)?;
        Ok(Self {
            id, _listener: listener, stream, shared, dirty: true, last: Duration::ZERO,
            damage: OutputDamageTracker::new(size, 1.0, Transform::Normal),
        })
    }

    pub fn watched(&self) -> bool {
        self.shared.borrow().watched
    }

    /// Sends a picture even if nothing changed.
    pub fn again(&mut self) {
        self.dirty = true;
    }

    /// What is shared has another size now, so the other side has to agree again.
    pub fn resize(&mut self, size: Size<i32, Physical>) {
        let offers = {
            let mut shared = self.shared.borrow_mut();
            if shared.size == size || size.w < 1 || size.h < 1 {
                return;
            }
            shared.size = size;
            shared.offers()
        };
        self.damage = OutputDamageTracker::new(size, 1.0, Transform::Normal);
        self.dirty = true;
        let mut pods: Vec<&Pod> = offers.iter().filter_map(|bytes| Pod::from_bytes(bytes)).collect();
        if let Err(err) = self.stream.update_params(&mut pods) {
            warn!("the new size was not taken: {err}");
        }
    }

    /// Sends a picture if it is different from the last. Tells how long to wait if it was too early for that.
    pub fn send(&mut self, renderer: &mut GlesRenderer, handle: &LoopHandle<'static, Rune>, elements: &[Final], now: Duration) -> Option<Duration> {
        let (size, apart) = {
            let shared = self.shared.borrow();
            let (size, _) = shared.agreed.filter(|(size, _)| shared.watched && *size == shared.size)?;
            (size, shared.apart)
        };
        self.dirty |= matches!(self.damage.damage_output(1, elements), Ok((Some(_), _)));
        if !self.dirty {
            return None;
        }
        // a millisecond of slack: screens aren't that exact
        let wait = (self.last + apart).saturating_sub(now + Duration::from_millis(1));
        if !wait.is_zero() {
            return Some(wait);
        }
        // SAFETY: a buffer that was taken is either queued again or belongs to `drawing` until it is
        unsafe {
            let buffer = self.stream.dequeue_raw_buffer();
            if buffer.is_null() {
                // the other side still looks at all of them
                return Some(Duration::from_millis(5));
            }
            let Some(ours) = (*buffer).user_data.cast::<Buffer>().as_mut() else {
                self.stream.queue_raw_buffer(buffer);
                return None;
            };
            (self.dirty, self.last) = (false, now);
            let data = &mut *(*(*buffer).buffer).datas;
            match ours {
                Buffer::Memory(memory) => {
                    let row = size.w as usize * 4;
                    match paint(renderer, size, elements) {
                        Ok(pixels) if pixels.len() == row * size.h as usize && pixels.len() <= memory.len => {
                            ptr::copy_nonoverlapping(pixels.as_ptr(), memory.at, pixels.len());
                        }
                        Ok(_) => warn!("a shared picture has the wrong size"),
                        Err(err) => warn!("a shared picture could not be drawn: {err}"),
                    }
                    *data.chunk = spa_sys::spa_chunk { offset: 0, size: (row * size.h as usize) as u32, stride: row as i32, flags: 0 };
                    self.stream.queue_raw_buffer(buffer);
                }
                Buffer::Gpu(dmabuf) => {
                    let drawn = renderer.bind(dmabuf).map_err(|err| err.to_string()).and_then(|mut target| {
                        OutputDamageTracker::new(size, 1.0, Transform::Normal)
                            .render_output(renderer, &mut target, 0, elements, color(BACKGROUND))
                            .map(|result| result.sync).map_err(|err| err.to_string())
                    });
                    let done = match drawn {
                        // the picture may only go out once the card has finished it
                        Ok(sync) => match sync.export() {
                            Some(fence) if !sync.is_reached() => Some(fence),
                            _ => { let _ = sync.wait(); None }
                        },
                        Err(err) => { warn!("a shared picture could not be drawn: {err}"); None }
                    };
                    (*data.chunk).size = 1;
                    let Some(fence) = done else {
                        self.stream.queue_raw_buffer(buffer);
                        return None;
                    };
                    self.shared.borrow_mut().drawing.push(buffer);
                    let (stream, shared) = (self.stream.clone(), self.shared.clone());
                    let finish = move || {
                        // not there any more if the buffer was taken away meanwhile
                        let mut shared = shared.borrow_mut();
                        if let Some(i) = shared.drawing.iter().position(|b| *b == buffer) {
                            shared.drawing.remove(i);
                            drop(shared);
                            stream.queue_raw_buffer(buffer);
                        }
                    };
                    let late = finish.clone();
                    let added = handle.insert_source(Generic::new(fence, Interest::READ, Mode::OneShot), move |_, _, _| {
                        finish();
                        Ok(PostAction::Remove)
                    });
                    if added.is_err() {
                        let _ = renderer.with_context(|gl| gl.Finish());
                        late();
                    }
                }
            }
        }
        None
    }
}

/// The other side has picked a format; the answer is what it needs to hear next.
fn settle(shared: &RefCell<Shared>, param: Option<&Pod>) -> Vec<Vec<u8>> {
    let mut shared = shared.borrow_mut();
    let mut info = VideoInfoRaw::new();
    let Some(param) = param.filter(|p| info.parse(p).is_ok()) else {
        shared.agreed = None;
        return Vec::new();
    };
    let size = Size::from((info.size().width as i32, info.size().height as i32));
    let fastest = info.max_framerate();
    shared.apart = if fastest.num == 0 { Duration::ZERO } else { Duration::from_secs_f64(fastest.denom as f64 / fastest.num as f64) };

    let layout = param.as_object().ok().and_then(|o| o.find_prop(Id(FormatProperties::VideoModifier.as_raw())));
    let modifier = match layout {
        None => None,
        // it can take several layouts: the card decides, and we ask again with that one
        Some(prop) if prop.flags().contains(PodPropFlags::DONT_FIXATE) => {
            let offered = match PodDeserializer::deserialize_from::<Choice<i64>>(prop.value().as_bytes()) {
                Ok((_, Choice(_, ChoiceEnum::Enum { default, alternatives }))) => [vec![default], alternatives].concat(),
                Ok((_, Choice(_, ChoiceEnum::None(only)))) => vec![only],
                _ => Vec::new(),
            };
            let offered: Vec<Modifier> = offered.into_iter().map(|m| Modifier::from(m as u64)).collect();
            return match shared.dmabuf(size, &offered) {
                Some(test) => {
                    let one = format(shared.size, shared.refresh, Some((&[test.format().modifier], true)));
                    [vec![one], shared.offers()].concat()
                }
                None => {
                    shared.gpu = None;
                    shared.offers()
                }
            };
        }
        Some(_) => Some(Modifier::from(info.modifier())),
    };
    let planes = match modifier {
        None => 1,
        Some(modifier) => match shared.dmabuf(size, &[modifier]) {
            Some(test) => test.num_planes(),
            None => {
                shared.gpu = None;
                return shared.offers();
            }
        },
    };
    shared.agreed = Some((size, modifier));
    vec![buffers(size, planes, modifier.is_some())]
}

/// Puts a picture of ours into a new buffer of the stream.
///
/// # Safety
/// `buffer` has to be one PipeWire has just added.
unsafe fn fill(shared: &mut Shared, buffer: *mut pw_sys::pw_buffer) {
    let Some((size, modifier)) = shared.agreed else { return };
    // SAFETY: the caller vouches for the buffer, and PipeWire for what it points at
    unsafe {
        let inner = &*(*buffer).buffer;
        let datas = slice::from_raw_parts_mut(inner.datas, inner.n_datas as usize);
        let ours = match modifier {
            Some(modifier) => {
                let Some(dmabuf) = shared.dmabuf(size, &[modifier]) else { return };
                if dmabuf.num_planes() != datas.len() {
                    return warn!("a shared picture has {} parts instead of {}", dmabuf.num_planes(), datas.len());
                }
                for (data, ((fd, stride), offset)) in datas.iter_mut().zip(dmabuf.handles().zip(dmabuf.strides()).zip(dmabuf.offsets())) {
                    (data.type_, data.flags) = (spa_sys::SPA_DATA_DmaBuf, spa_sys::SPA_DATA_FLAG_READWRITE);
                    (data.fd, data.mapoffset, data.maxsize, data.data) = (fd.as_raw_fd() as i64, 0, 1, ptr::null_mut());
                    *data.chunk = spa_sys::spa_chunk { offset, size: 1, stride: stride as i32, flags: 0 };
                }
                Buffer::Gpu(dmabuf)
            }
            None => {
                let len = size.w as usize * size.h as usize * 4;
                let memory = match Memory::new(len) {
                    Ok(memory) => memory,
                    Err(err) => return warn!("no memory for a shared picture: {err}"),
                };
                let Some(data) = datas.first_mut() else { return };
                (data.type_, data.flags) = (spa_sys::SPA_DATA_MemFd, spa_sys::SPA_DATA_FLAG_READWRITE);
                (data.fd, data.mapoffset, data.maxsize) = (memory.file.as_raw_fd() as i64, 0, len as u32);
                data.data = memory.at.cast();
                Buffer::Memory(memory)
            }
        };
        (*buffer).user_data = Box::into_raw(Box::new(ours)).cast();
    }
}

fn bytes(type_: SpaTypes, id: ParamType, properties: Vec<Property>) -> Vec<u8> {
    let object = Value::Object(Object { type_: type_.as_raw(), id: id.as_raw(), properties });
    PodSerializer::serialize(Cursor::new(Vec::new()), &object).expect("writing to memory can't fail").0.into_inner()
}

/// A picture format. With layouts it lives in the card's memory; `settled` when there is just the one left.
fn format(size: Size<i32, Physical>, refresh: i32, layouts: Option<(&[Modifier], bool)>) -> Vec<u8> {
    let id = |n: u32| Value::Id(Id(n));
    let fastest = Fraction { num: (refresh as u32).div_ceil(1000), denom: 1 };
    let speeds = ChoiceEnum::Range { default: fastest, min: Fraction { num: 1, denom: 1 }, max: fastest };
    let mut properties = vec![
        Property::new(FormatProperties::MediaType.as_raw(), id(MediaType::Video.as_raw())),
        Property::new(FormatProperties::MediaSubtype.as_raw(), id(MediaSubtype::Raw.as_raw())),
        Property::new(FormatProperties::VideoFormat.as_raw(), id(VideoFormat::BGRx.as_raw())),
        Property::new(FormatProperties::VideoSize.as_raw(), Value::Rectangle(SpaRectangle { width: size.w as u32, height: size.h as u32 })),
        // pictures come when something changes, not in a steady beat
        Property::new(FormatProperties::VideoFramerate.as_raw(), Value::Fraction(Fraction { num: 0, denom: 1 })),
        Property::new(FormatProperties::VideoMaxFramerate.as_raw(), Value::Choice(ChoiceValue::Fraction(Choice(ChoiceFlags::empty(), speeds)))),
    ];
    if let Some((layouts, settled)) = layouts {
        let all: Vec<i64> = layouts.iter().map(|m| u64::from(*m) as i64).collect();
        let (flags, value) = if settled {
            (PropertyFlags::MANDATORY, Value::Long(all[0]))
        } else {
            let any = ChoiceEnum::Enum { default: all[0], alternatives: all };
            (PropertyFlags::MANDATORY | PropertyFlags::DONT_FIXATE, Value::Choice(ChoiceValue::Long(Choice(ChoiceFlags::empty(), any))))
        };
        properties.insert(3, Property { key: FormatProperties::VideoModifier.as_raw(), flags, value });
    }
    bytes(SpaTypes::ObjectParamFormat, ParamType::EnumFormat, properties)
}

/// How many buffers there are, and what kind.
fn buffers(size: Size<i32, Physical>, planes: usize, on_card: bool) -> Vec<u8> {
    let kind = 1 << if on_card { spa_sys::SPA_DATA_DmaBuf } else { spa_sys::SPA_DATA_MemFd };
    let choice = |c| Value::Choice(ChoiceValue::Int(Choice(ChoiceFlags::empty(), c)));
    let mut properties = vec![
        Property::new(spa_sys::SPA_PARAM_BUFFERS_buffers, choice(ChoiceEnum::Range { default: 4, min: 2, max: 8 })),
        Property::new(spa_sys::SPA_PARAM_BUFFERS_blocks, Value::Int(planes as i32)),
        Property::new(spa_sys::SPA_PARAM_BUFFERS_dataType, choice(ChoiceEnum::Flags { default: kind, flags: vec![kind] })),
    ];
    if !on_card {
        properties.push(Property::new(spa_sys::SPA_PARAM_BUFFERS_size, Value::Int(size.w * size.h * 4)));
        properties.push(Property::new(spa_sys::SPA_PARAM_BUFFERS_stride, Value::Int(size.w * 4)));
    }
    bytes(SpaTypes::ObjectParamBuffers, ParamType::Buffers, properties)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_say_what_they_mean() {
        let read = |bytes: Vec<u8>| {
            let mut info = VideoInfoRaw::new();
            info.parse(Pod::from_bytes(&bytes).unwrap()).unwrap();
            (info.size().width, info.size().height, info.modifier(), info.format())
        };
        let size = (1920, 1080).into();
        assert_eq!(read(format(size, 100_000, Some((&[Modifier::from(7u64)], true)))), (1920, 1080, 7, VideoFormat::BGRx));
        assert_eq!(read(format(size, 59_940, None)), (1920, 1080, 0, VideoFormat::BGRx));
    }
}
