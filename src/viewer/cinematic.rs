//! Original movie IDs and Bink packets feed the existing surface and audio
//! output. Only compressed data from archive mounts requires a memory copy.
use super::*;
use arcanum_rs::{
    content::{load_mes, read_bounded},
    vfs::Vfs,
};
use infinitier_bik_decoder::{AudioDecoder, VideoDecoder, VideoFrame, parse_header};
use rodio::{
    Sink, Source,
    buffer::SamplesBuffer,
    queue::{self, SourcesQueueInput},
};
use std::{
    collections::VecDeque,
    io::{Cursor, Read, Seek, SeekFrom},
    sync::mpsc::{self, Receiver, TryRecvError},
};
mod fade;
pub(super) use fade::CampaignFade;

trait ClipReader: Read + Seek + Send {}
impl<T: Read + Seek + Send> ClipReader for T {}

struct Packet {
    pixels: Vec<u8>,
    samples: Vec<i16>,
}

fn rgba(image: &VideoFrame, w: usize, h: usize) -> Vec<u8> {
    let mut result = vec![0; w * h * 4];
    for (y, line) in result.chunks_exact_mut(4 * w).enumerate() {
        for (x, pixel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let l = i32::from(image.y.data[y * image.y.stride + x]) * 256;
            let u = i32::from(image.u.data[(y / 2) * image.u.stride + x / 2]) - 128;
            let v = i32::from(image.v.data[(y / 2) * image.v.stride + x / 2]) - 128;
            let component = |c: i32| ((l + c + 128) >> 8).clamp(0, 255) as u8;
            pixel.copy_from_slice(&[
                component(359 * v),
                component(-88 * u - 183 * v),
                component(454 * u),
                255,
            ]);
        }
    }
    result
}

struct Stream {
    input: Box<dyn ClipReader>,
    header: infinitier_bik_decoder::BikHeader,
    video: VideoDecoder,
    audio: Option<AudioDecoder>,
    track: usize,
}
impl Stream {
    fn resource(vfs: &mut Vfs, path: &str, track: u32) -> Result<(String, Self), String> {
        let resolution = vfs.resolve(path).map_err(|e| e.to_string())?;
        let winner = resolution
            .winner()
            .ok_or_else(|| format!("Missing movie {path}"))?;
        let source = format!("{} ({})", resolution.path, winner.mount.path.display());
        let input: Box<dyn ClipReader> = match vfs.open_loose(path).map_err(|e| e.to_string())? {
            Some(file) => Box::new(std::io::BufReader::new(file)),
            None => Box::new(Cursor::new(
                read_bounded(vfs, path, 256 * 1024 * 1024)
                    .map_err(|e| e.to_string())?
                    .1,
            )),
        };
        Ok((source, Self::open(input, track)?))
    }

    fn open(mut input: Box<dyn ClipReader>, track_id: u32) -> Result<Self, String> {
        let length = input.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
        input.rewind().map_err(|e| e.to_string())?;
        let mut fixed = [0; 44];
        input.read_exact(&mut fixed).map_err(|e| e.to_string())?;
        let tracks = u32::from_le_bytes(fixed[40..44].try_into().unwrap());
        if 44 + u64::from(tracks) * 12 > length || tracks > 256 {
            return Err("Invalid Bink track table".into());
        }
        // BinkSetSoundTrack takes an ID, which need not be the packet index.
        // The decoder exposes channel formats but skips the third track table.
        let track = if track_id == 0 {
            0
        } else {
            input
                .seek(SeekFrom::Start(44 + u64::from(tracks) * 8))
                .map_err(|e| e.to_string())?;
            let mut ids = vec![0; tracks as usize * 4];
            input.read_exact(&mut ids).map_err(|e| e.to_string())?;
            ids.as_chunks::<4>()
                .0
                .iter()
                .position(|id| u32::from_le_bytes(*id) == track_id)
                .ok_or_else(|| format!("Missing Bink track ID {track_id}"))?
        };
        let header = parse_header(&mut input).map_err(|e| e.to_string())?;
        if u64::from(header.width) * u64::from(header.height) > MAX_SURFACE_PIXELS as u64
            || header.max_frame_size > 128 * 1024 * 1024
            || header.file_size > length
            || header
                .frames
                .iter()
                .any(|f| u64::from(f.pos) + u64::from(f.size) > length)
        {
            return Err("Invalid Bink frame dimensions or index".into());
        }
        let video = VideoDecoder::new(&header).map_err(|e| e.to_string())?;
        let audio = header
            .audio_tracks
            .get(track)
            .map(AudioDecoder::new)
            .transpose()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            input,
            header,
            video,
            audio,
            track,
        })
    }
    fn decode(mut self, mut emit: impl FnMut(Packet) -> bool) -> Result<(), String> {
        let mut buffer = Vec::new();
        for frame in &self.header.frames {
            self.input
                .seek(SeekFrom::Start(u64::from(frame.pos)))
                .map_err(|e| e.to_string())?;
            buffer.resize(frame.size as usize, 0);
            self.input
                .read_exact(&mut buffer)
                .map_err(|e| e.to_string())?;
            let mut payload = &buffer[..];
            let mut samples = Vec::new();
            for i in 0..self.header.audio_tracks.len() {
                let (length, rest) = payload
                    .split_at_checked(4)
                    .ok_or("Incomplete Bink audio header")?;
                let (audio, rest) = rest
                    .split_at_checked(u32::from_le_bytes(length.try_into().unwrap()) as usize)
                    .ok_or("Incomplete Bink audio packet")?;
                if i == self.track && !audio.is_empty() {
                    samples = self
                        .audio
                        .as_mut()
                        .unwrap()
                        .decode_packet(audio)
                        .map_err(|e| e.to_string())?;
                }
                payload = rest;
            }
            let image = self
                .video
                .decode_frame(payload)
                .map_err(|e| e.to_string())?;
            let pixels = rgba(
                image,
                self.header.width as usize,
                self.header.height as usize,
            );
            if !emit(Packet { pixels, samples }) {
                break;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Destination {
    Menu,
    Game,
    Credits,
    Campaign { track: u32 },
}

#[derive(Clone, Copy, serde::Serialize)]
#[serde(untagged)]
pub(super) enum Clip {
    Number(i32),
    Path(&'static str),
}
impl std::fmt::Display for Clip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Number(id) => write!(f, "{id}"),
            Self::Path(path) => f.write_str(path),
        }
    }
}

pub(super) struct Playback {
    source: String,
    id: Clip,
    pending: VecDeque<Clip>,
    after: Destination,
    packets: Receiver<Result<Packet, String>>,
    buffer: VecDeque<Vec<u8>>,
    asset: Arc<LoadedFrame>,
    period: Duration,
    count: u32,
    presented: u32,
    ended: bool,
    clock: Option<Instant>,
    audio_progress: Option<(Duration, Instant)>,
    audio: Option<Sink>,
    pcm: Option<Arc<SourcesQueueInput>>,
    rate: u32,
    channels: u16,
    samples: u64,
}

pub(super) struct Slide {
    pub(super) asset: Arc<LoadedFrame>,
    source: String,
    pub(super) speech: Option<Sink>,
    pub(super) duration: Duration,
    progress: Option<(Duration, Instant)>,
}

impl Slide {
    pub(super) fn load(vfs: &mut Vfs, id: i32, audio: Option<&Audio>) -> Result<Self, String> {
        let table = load_mes(vfs, "rules/slide.mes").map_err(|e| e.to_string())?;
        let mut paths = table
            .mes
            .get(id)
            .ok_or_else(|| format!("Missing slide {id}"))?
            .split_whitespace();
        let path = format!("slide/{}", paths.next().ok_or("Missing slide bitmap")?);
        let speech_path = format!(
            "sound/speech/slide/{}",
            paths.next().ok_or("Missing slide speech")?
        );
        let (source, data) =
            read_bounded(vfs, &path, 32 * 1024 * 1024).map_err(|e| e.to_string())?;
        let bmp = arcanum_rs::content::map_atlas::decode_bmp(&data)
            .map_err(|e| format!("{source}: {e}"))?;
        let voice = read_bounded(vfs, &speech_path, 64 * 1024 * 1024)
            .map_err(|e| e.to_string())
            .and_then(|(_, bytes)| {
                rodio::Decoder::builder()
                    .with_byte_len(bytes.len() as u64)
                    .with_data(Cursor::new(bytes))
                    .with_seekable(true)
                    .build()
                    .map_err(|e| e.to_string())
            })
            .map_err(|e| eprintln!("Slide speech {speech_path}: {e}"))
            .ok();
        let duration = voice
            .as_ref()
            .and_then(Source::total_duration)
            .unwrap_or(Duration::from_secs(3));
        let speech = voice.and_then(|voice| {
            let sink = audio?.movie_sink()?;
            sink.append(voice);
            Some(sink)
        });
        Ok(Self {
            source: source.to_string(),
            asset: hud::generated_frame(
                &path,
                SpriteFrame {
                    width: bmp.size.0,
                    height: bmp.size.1,
                    hotspot: (0, 0),
                    offset: (0, 0),
                    pixels: bmp.pixels,
                },
            ),
            duration,
            speech,
            progress: None,
        })
    }

    pub(super) fn finished(&mut self, start: Instant, now: Instant) -> bool {
        let elapsed = now.saturating_duration_since(start);
        let Some(sink) = &self.speech else {
            return elapsed >= self.duration;
        };
        let position = sink.get_pos();
        let (previous, changed) = self.progress.get_or_insert((position, now));
        if *previous != position {
            (*previous, *changed) = (position, now);
        }
        sink.empty()
            || (elapsed >= self.duration && now.duration_since(*changed) >= Duration::from_secs(2))
    }
}

impl Playback {
    fn open(
        vfs: &mut Vfs,
        id: Clip,
        after: Destination,
        audio: Option<&Audio>,
    ) -> Result<Self, String> {
        let track = match after {
            Destination::Campaign { track } => track,
            _ => 0,
        };
        let path = match id {
            Clip::Number(number) => {
                let table = load_mes(vfs, "movies/movies.mes").map_err(|e| e.to_string())?;
                let name = table
                    .mes
                    .get(number)
                    .ok_or_else(|| format!("Missing movie {id} in {}", table.source))?;
                format!("movies/{}", name.trim())
            }
            Clip::Path(path) => path.to_owned(),
        };
        let (source, stream) = Stream::resource(vfs, &path, track)?;
        let (w, h) = (stream.header.width, stream.header.height);
        let period = Duration::from_secs_f64(1. / stream.header.fps());
        let count = stream.header.frame_count;
        let (rate, channels) = stream
            .header
            .audio_tracks
            .get(stream.track)
            .map_or((0, 0), |t| (u32::from(t.sample_rate), t.flags.channels()));
        let (audio, pcm) = audio
            .filter(|_| rate > 0)
            .and_then(Audio::movie_sink)
            .map(|sink| {
                let (queue, samples) = queue::queue(true);
                sink.append(samples);
                (sink, queue)
            })
            .unzip();
        let asset = hud::generated_frame(
            &path,
            SpriteFrame {
                width: w,
                height: h,
                hotspot: (0, 0),
                offset: (0, 0),
                pixels: Vec::new(),
            },
        );
        let (send, packets) = mpsc::sync_channel(2);
        std::thread::Builder::new()
            .name("arcanum-bink".into())
            .spawn(move || {
                if let Err(e) = stream.decode(|packet| send.send(Ok(packet)).is_ok()) {
                    let _ = send.send(Err(e));
                }
            })
            .map_err(|e| e.to_string())?;
        eprintln!(
            "Cinematic {id} {source}, {w}x{h}, {count} frames, {rate} Hz, {channels} channels"
        );
        Ok(Self {
            source,
            id,
            pending: Default::default(),
            after,
            packets,
            buffer: Default::default(),
            asset,
            period,
            count,
            presented: 0,
            ended: false,
            clock: None,
            audio_progress: None,
            audio,
            pcm,
            rate,
            channels,
            samples: 0,
        })
    }

    fn slide(vfs: &mut Vfs, id: i32, audio: Option<&Audio>) -> Result<Self, String> {
        let Slide {
            source,
            asset,
            speech,
            ..
        } = Slide::load(vfs, id, audio)?;
        if let Some(sink) = &speech {
            sink.play();
        }
        Ok(Self {
            source,
            id: Clip::Number(id),
            pending: Default::default(),
            after: Destination::Credits,
            packets: mpsc::channel().1,
            buffer: Default::default(),
            asset,
            period: Duration::from_secs(3),
            count: 1,
            presented: 1,
            ended: true,
            clock: Some(Instant::now()),
            audio_progress: None,
            audio: speech,
            pcm: None,
            rate: 0,
            channels: 0,
            samples: 0,
        })
    }
    fn elapsed(&self) -> Duration {
        self.clock.map_or(Duration::ZERO, |start| {
            self.audio
                .as_ref()
                .filter(|sink| !sink.empty())
                .map_or_else(|| start.elapsed(), |sink| sink.get_pos())
        })
    }
    fn update(
        &mut self,
        upload: impl FnOnce(&Arc<LoadedFrame>, &[u8]) -> Result<(), String>,
    ) -> Result<bool, String> {
        while self.buffer.len() < 3 && !self.ended {
            match self.packets.try_recv() {
                Ok(packet) => {
                    let packet = packet?;
                    self.samples += packet.samples.len() as u64;
                    if let Some(queue) = &self.pcm
                        && !packet.samples.is_empty()
                    {
                        queue.append(SamplesBuffer::new(
                            self.channels,
                            self.rate,
                            packet
                                .samples
                                .into_iter()
                                .map(|s| f32::from(s) / 32768.)
                                .collect::<Vec<_>>(),
                        ));
                    }
                    self.buffer.push_back(packet.pixels);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.ended = true;
                    if self.presented as usize + self.buffer.len() != self.count as usize {
                        return Err("Movie decoder stopped before the final frame".into());
                    }
                }
            }
        }
        if self.clock.is_some()
            && let Some(sink) = &self.audio
            && !sink.empty()
        {
            let position = sink.get_pos();
            let (previous, changed) = self
                .audio_progress
                .get_or_insert((position, Instant::now()));
            if position != *previous {
                *previous = position;
                *changed = Instant::now();
            } else if changed.elapsed() >= Duration::from_secs(2) {
                eprintln!(
                    "Cinematic {}: audio device stopped advancing at {position:?}",
                    self.id
                );
                self.audio = None;
                self.pcm = None;
                self.clock = Instant::now().checked_sub(position);
            }
        }
        let elapsed = self.elapsed();
        let mut current = None;
        while elapsed >= self.period * self.presented
            && let Some(next) = self.buffer.pop_front()
        {
            current = Some(next);
            self.presented += 1;
        }
        if let Some(frame) = current {
            upload(&self.asset, &frame)?;
            if self.clock.is_none() {
                self.clock = Some(Instant::now());
                if let Some(sink) = &self.audio {
                    sink.play();
                }
            }
        }
        Ok(self.ended
            && self.presented == self.count
            && elapsed >= self.period * self.count
            && (self.after != Destination::Credits || self.audio.as_ref().is_none_or(Sink::empty)))
    }
    pub(super) fn next_tick(&self) -> Duration {
        if self.after == Destination::Credits && self.clock.is_some() {
            return Duration::from_millis(125);
        }
        if self.clock.is_none() {
            return Duration::from_millis(5);
        }
        (self.period * self.presented)
            .saturating_sub(self.elapsed())
            .clamp(
                Duration::from_millis(4),
                self.period.max(Duration::from_millis(4)),
            )
    }
    fn draw(&self, size: (u32, u32)) -> Option<OverlayDraw<'_>> {
        if self.presented == 0 {
            return None;
        }
        let frame = &self.asset.decoded.frame;
        let scale = (f64::from(size.0) / f64::from(frame.width))
            .min(f64::from(size.1) / f64::from(frame.height));
        let (w, h) = (
            (f64::from(frame.width) * scale) as f32,
            (f64::from(frame.height) * scale) as f32,
        );
        let rect = [(size.0 as f32 - w) * 0.5, (size.1 as f32 - h) * 0.5, w, h];
        Some(OverlayDraw {
            asset: &self.asset,
            additive: false,
            opacity: 255,
            rect,
            clip: rect,
        })
    }
    pub(super) fn diagnostic(&self) -> serde_json::Value {
        serde_json::json!({"id":self.id,"resource":self.source,"frame":self.presented,"frame_count":self.count,"elapsed_ms":self.elapsed().as_millis(),"audio_output":self.audio.is_some(),"pcm_samples":self.samples,"sample_rate":self.rate,"channels":self.channels,"pending":self.pending})
    }

    fn key(&mut self, key: &Key, state: ElementState, repeat: bool) -> Option<&'static str> {
        if !state.is_pressed() || repeat {
            return None;
        }
        if *key == Key::Named(NamedKey::Escape) {
            if self.after == Destination::Credits {
                self.pending.clear();
            }
            Some("skipped")
        } else {
            (self.after == Destination::Credits).then_some("advanced")
        }
    }
}

impl Viewer<'_> {
    pub(super) fn play_movies(
        &mut self,
        ids: VecDeque<i32>,
        start_game: bool,
        events: &ActiveEventLoop,
    ) {
        self.play_sequence(
            ids.into_iter().map(Clip::Number).collect(),
            if start_game {
                Destination::Game
            } else {
                Destination::Menu
            },
            events,
        )
    }

    pub(super) fn play_sequence(
        &mut self,
        mut ids: VecDeque<Clip>,
        after: Destination,
        events: &ActiveEventLoop,
    ) {
        self.movie = None;
        if !ids.is_empty()
            && let Some(audio) = &mut self.audio
        {
            audio.cinematic();
        }
        if let ViewContent::Stream {
            inventory_reader: Some(reader),
            ..
        } = &mut self.content
        {
            while let Some(id) = ids.pop_front() {
                let opened = match (after, id) {
                    (Destination::Credits, Clip::Number(n)) => {
                        Playback::slide(reader.resources(), n, self.audio.as_ref())
                    }
                    _ => Playback::open(reader.resources(), id, after, self.audio.as_ref()),
                };
                match opened {
                    Ok(mut movie) => {
                        movie.pending = ids;
                        self.movie = Some(movie);
                        if let Some(view) = &self.view {
                            view.window.set_cursor_visible(false);
                            view.window.request_redraw();
                        }
                        self.update_control_flow(events);
                        return;
                    }
                    Err(e) => eprintln!("Skipping cinematic {id}: {e}"),
                }
            }
        }
        if matches!(after, Destination::Campaign { .. }) {
            self.end_script_media(events);
            return;
        }
        if let Some(view) = &self.view {
            view.window.set_cursor_visible(true);
            view.window.request_redraw();
        }
        if after == Destination::Game {
            self.menu_action(MenuCommand::EnterGame, events);
        } else if let Some(audio) = &mut self.audio {
            audio.main_menu();
        }
        self.update_control_flow(events);
    }

    pub(super) fn movie_event(&mut self, event: WindowEvent, events: &ActiveEventLoop) {
        let view = self.view.as_mut().unwrap();
        let movie = self.movie.as_mut().unwrap();
        let reason = match event {
            WindowEvent::CloseRequested => {
                events.exit();
                return;
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => {
                let Some(reason) = movie.key(&event.logical_key, event.state, event.repeat) else {
                    return;
                };
                if matches!(movie.after, Destination::Campaign { .. }) {
                    self.dismiss_key = Some(event.physical_key);
                }
                reason
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                ..
            } if movie.after == Destination::Credits => "advanced",
            WindowEvent::Resized(_) => {
                view.window.request_redraw();
                return;
            }
            WindowEvent::RedrawRequested => {
                let size = view.window.inner_size();
                match movie.update(|asset, pixels| view.renderer.stream_rgba(asset, pixels)) {
                    Ok(false) => {
                        if size.width > 0 && size.height > 0 {
                            let size = (size.width, size.height);
                            if let Err(e) = view.renderer.redraw(
                                (size, 1),
                                [0; 3],
                                std::iter::empty(),
                                movie.draw(size),
                                &view.window,
                                false,
                            ) {
                                self.fail(events, e);
                                return;
                            }
                            view.submitted_frames += 1;
                        }
                        self.update_control_flow(events);
                        return;
                    }
                    Ok(true) => "completed",
                    Err(e) => {
                        eprintln!("Cinematic playback: {e}");
                        "failed"
                    }
                }
            }
            _ => return,
        };
        eprintln!(
            "Cinematic {} {reason} at frame {}/{}",
            movie.id, movie.presented, movie.count
        );
        let ids = std::mem::take(&mut movie.pending);
        let after = movie.after;
        self.play_sequence(ids, after, events);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play_campaign_movie(vfs: &mut Vfs, id: i32, track: u32, skip: bool) {
        let escape = Key::Named(NamedKey::Escape);
        let after = Destination::Campaign { track };
        let mut movie = Playback::open(vfs, Clip::Number(id), after, None).unwrap();
        let (path, frames) = match id {
            2 => ("movies/51169.bik", 302),
            3 => ("movies/91568.bik", 363),
            4 => ("movies/02112.bik", 2100),
            5 => ("movies/g0021.bik", 414),
            6 => ("movies/a0021.bik", 2432),
            _ => panic!("unexpected campaign movie {id}"),
        };
        assert!(movie.source.to_lowercase().contains(path));
        assert_eq!(
            (movie.count, movie.rate, movie.channels),
            (frames, 44100, 2)
        );
        let mut uploaded = 0;
        let deadline = Instant::now() + Duration::from_secs(300);
        loop {
            assert!(Instant::now() < deadline, "decoder did not finish");
            let done = movie
                .update(|_, rgba| {
                    assert_eq!(rgba.len(), 800 * 400 * 4);
                    uploaded += 1;
                    Ok(())
                })
                .unwrap();
            if uploaded > 0 {
                assert_eq!(
                    movie.draw((1280, 720)).unwrap().rect,
                    [0., 40., 1280., 640.]
                );
                assert_eq!(
                    movie.draw((1920, 1080)).unwrap().rect,
                    [0., 60., 1920., 960.]
                );
                if skip {
                    assert!(!done && movie.presented < movie.count);
                    assert!(movie.key(&escape, ElementState::Released, false).is_none());
                    assert!(movie.key(&escape, ElementState::Pressed, true).is_none());
                    assert_eq!(
                        movie.key(&escape, ElementState::Pressed, false),
                        Some("skipped")
                    );
                    break;
                }
                // Advance the silent clock. Decode and upload still follow
                // the production bounded packet queue and final-frame checks.
                movie.clock = Instant::now().checked_sub(movie.period * movie.count);
            }
            if done {
                assert_eq!(movie.presented, movie.count);
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(movie.samples > 0);
        assert_eq!(movie.after, after);
        assert!(movie.pending.is_empty());
    }

    #[test]
    #[ignore = "requires installed original cinematic resources and the nasrudin campaign slot"]
    fn installed_campaign_movie_completion_and_skip() {
        use super::super::interaction_tests::{reply, resources, scene};
        let store = save::Store::user().unwrap();
        let slot = store
            .slots()
            .unwrap()
            .into_iter()
            .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == "nasrudin"))
            .unwrap();
        let state = store.load(&slot.id).unwrap();
        let npc = "2:b0eb1aa3e0bea14fa7f89347b763f681";
        for skip in [false, true] {
            let mut world = scene((46191, 120878), Some(&state));
            let mut reader = InventoryReader::new(resources());
            let clock = Clock::from_save(state.clock);
            world.set_game_hour(clock.hour(Duration::ZERO));
            world.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
            reader.tick_script_calls(&mut world, clock.game_second(Duration::ZERO));
            let mut hud = Hud::load(&ThemeSource::hud(), reader.resources(), Some(100)).unwrap();
            reader.talk_to_actor(&mut world, npc).unwrap();
            for id in [3, 27, 108, 113, 47, 55, 60, 66, 71, 77, 84, 1506, 1508] {
                reply(&mut world, &mut reader, &mut hud, id).assert_idle();
            }
            let fade = world.take_script_fade().unwrap();
            play_campaign_movie(reader.resources(), fade.movie, fade.sound, skip);
            assert!(reader.finish_script_fade(&mut world).unwrap());
            assert!(!reader.finish_script_fade(&mut world).unwrap());
            let resumed = world.conversation().unwrap();
            assert_eq!(resumed.target, npc);
            assert_eq!(resumed.turn.line, 90);
            for id in [95, 500, 505, 510, 515, 525] {
                reply(&mut world, &mut reader, &mut hud, id).assert_idle();
            }
            assert!(world.script_state().marked_areas.contains(&52));
            assert!(world.conversation().is_none());
            assert!(!world.script_fade_pending());
        }
    }

    #[test]
    #[ignore = "requires installed original cinematic resources"]
    fn installed_frontend_movies_and_alternate_track() {
        let mut vfs = super::super::interaction_tests::resources();
        let escape = Key::Named(NamedKey::Escape);
        play_campaign_movie(&mut vfs, 4, 1, true);
        let tracks = [0, 1].map(|track| {
            let (_, stream) = Stream::resource(&mut vfs, "movies/02112.bik", track).unwrap();
            let mut pcm = Vec::new();
            stream
                .decode(|packet| {
                    pcm.extend(packet.samples);
                    pcm.len() < 2 * 2 * 44100
                })
                .unwrap();
            pcm
        });
        assert!(
            tracks[0] != tracks[1],
            "same decoded audio for both track IDs"
        );
        for (id, after) in [(8, Destination::Menu), (1, Destination::Game)] {
            let mut movie = Playback::open(&mut vfs, Clip::Number(id), after, None).unwrap();
            assert_eq!(
                movie.key(&escape, ElementState::Pressed, false),
                Some("skipped")
            );
            assert_eq!(movie.after, after);
        }
    }

    #[test]
    #[ignore = "requires installed original cinematic resources"]
    fn installed_kerghan_movie_completion_and_skip() {
        let mut vfs = super::super::interaction_tests::resources();
        for skip in [false, true] {
            play_campaign_movie(&mut vfs, 6, 0, skip);
        }
    }

    #[test]
    #[ignore = "requires installed original movies and M138's campaign handoff checkpoints"]
    fn installed_kerghan_ending_movies_and_slides() {
        use super::super::interaction_tests::{resources, scene};
        let store = save::Store::user().unwrap();
        let slots = store.slots().unwrap();
        for (name, first, skip) in [
            ("M138 - Shell with Vendigroth Device", 3, false),
            ("M138 - Device ending", 3, true),
            ("M138 - Falchion ending", 2, false),
        ] {
            let slot = slots
                .iter()
                .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == name))
                .unwrap();
            let state = store.load(&slot.id).unwrap();
            let mut world = scene(state.tile, Some(&state));
            let mut reader = InventoryReader::new(resources());
            if !world.script_state().ending_requested {
                let objects = serde_json::to_value(&state.objects).unwrap();
                let shell = objects["magick"]["offsets"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .find(|(_, o)| o["prototype"] == 27389)
                    .unwrap()
                    .0;
                let device = "2:68edd5cf0317ea489de072b0d07cf444";
                #[cfg(target_os = "linux")]
                {
                    use arcanum_rs::{
                        developer::dispatch_args,
                        developer_ipc::{Call, Reply, Server, VERSION, call},
                    };
                    let server = Server::bind_automatic(|| {}).unwrap();
                    let mut runtime = super::super::development::ItemUse {
                        reader: &mut reader,
                        world: &mut world,
                    };
                    for (n, command, argument) in
                        [(1, "useitem", device), (2, "itemtarget", shell.as_str())]
                    {
                        let path = server.path().to_owned();
                        let request = Call {
                            version: VERSION,
                            id: n,
                            command: command.into(),
                            args: vec![argument.into()],
                        };
                        let client = std::thread::spawn(move || call(&path, &request).unwrap());
                        let job = server.jobs.recv_timeout(Duration::from_secs(5)).unwrap();
                        let (name, result) =
                            dispatch_args(&job.call.command, &job.call.args, &mut runtime);
                        job.reply
                            .send(Reply::result(job.call.id, name, result))
                            .unwrap();
                        let response = client.join().unwrap();
                        assert_eq!(response["status"], "completed", "{response}");
                    }
                }
                #[cfg(not(target_os = "linux"))]
                {
                    reader.use_backpack_item(&mut world, device, false).unwrap();
                    world.target_selected_item(shell).unwrap();
                }
                reader.resolve_targeted_action(&mut world, Duration::ZERO);
            }
            assert!(world.script_state().ending_requested);
            let second = Clock::from_save(state.clock).game_second(Duration::ZERO);
            for id in [first, 5] {
                assert!(!world.take_ending());
                let fade = reader
                    .begin_script_fade(&mut world, Duration::ZERO)
                    .unwrap();
                assert_eq!(fade.movie, id);
                play_campaign_movie(reader.resources(), id, fade.sound, skip);
                reader.finish_script_fade(&mut world).unwrap();
                reader.tick_script_calls(&mut world, second + 16);
            }
            assert!(world.take_ending() && !world.take_ending());
            reader.tick_script_calls(&mut world, second + 32);
            assert!(!world.script_fade_pending());
            let slides = arcanum_rs::content::script::ending_slides(
                reader.resources(),
                world.script_state(),
            )
            .unwrap();
            assert!(!slides.is_empty());
            for id in slides {
                let slide = Slide::load(reader.resources(), id, None).unwrap();
                assert!(
                    slide.duration > Duration::from_secs(3),
                    "missing narration for slide {id}"
                );
            }
        }
    }
    #[test]
    #[ignore = "requires the installed original Bink movies"]
    fn installed_bink_movies_decode_to_the_end_with_audio() {
        let root = std::env::var_os("ARCANUM_GAME_DIR").expect("set ARCANUM_GAME_DIR");
        let mut vfs = Vfs::from_game(&root, arcanum_rs::vfs::Policy::Ce).unwrap();
        let table = load_mes(&mut vfs, "movies/movies.mes").unwrap();
        for (id, name) in table.mes.entries().filter(|(id, _)| *id > 0) {
            let (_, stream) =
                Stream::resource(&mut vfs, &format!("movies/{}", name.trim()), 0).unwrap();
            let count = stream.header.frame_count;
            let length = (stream.header.width * stream.header.height * 4) as usize;
            let mut frames = 0;
            let mut samples = 0;
            let mut audible = false;
            stream
                .decode(|packet| {
                    assert_eq!(packet.pixels.len(), length);
                    frames += 1;
                    samples += packet.samples.len();
                    audible |= packet.samples.iter().any(|s| s.unsigned_abs() > 256);
                    true
                })
                .unwrap();
            assert_eq!(frames, count, "movie {id}");
            assert!(audible, "movie {id}");
            eprintln!("Movie {id}: {frames} frames, {samples} decoded PCM samples");
        }
    }
}
