//! Volume, outputs, per-app volume, and the live levels behind the music animation.
#![allow(non_snake_case)] // for `IPolicyConfig`, whose names are not ours
use crate::util::{process_path, take};
use crate::Post;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Devices::Properties::DEVPKEY_Device_FriendlyName;
use windows::Win32::Foundation::{HANDLE, PROPERTYKEY};
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub headphones: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    /// Program path, or empty for system sounds.
    pub exe: String,
    pub volume: f32,
    pub muted: bool,
    pub playing: bool,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sound {
    pub volume: f32,
    pub muted: bool,
    /// Id of the output in use; empty when there is none.
    pub device: String,
    pub devices: Vec<Device>,
    pub sessions: Vec<Session>,
}
#[derive(Clone, Debug)]
pub enum Cmd {
    Refresh,
    Volume(f32),
    /// Change by hundredths.
    Step(i32),
    ToggleMute,
    Device(String),
    Session(String, f32),
    SessionMute(String, bool),
    /// Keep the per-app list fresh; only while someone is looking at it.
    Watch(bool),
}

#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn a(&self) -> HRESULT;
    fn b(&self) -> HRESULT;
    fn c(&self) -> HRESULT;
    fn d(&self) -> HRESULT;
    fn e(&self) -> HRESULT;
    fn f(&self) -> HRESULT;
    fn g(&self) -> HRESULT;
    fn h(&self) -> HRESULT;
    fn i(&self) -> HRESULT;
    fn j(&self) -> HRESULT;
    fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}
const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

#[implement(IAudioEndpointVolumeCallback, IMMNotificationClient, IAudioSessionNotification, IAudioSessionEvents)]
struct Listener(Box<dyn Fn()>);
impl IAudioEndpointVolumeCallback_Impl for Listener_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        self.0();
        Ok(())
    }
}
impl IMMNotificationClient_Impl for Listener_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        self.0();
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        self.0();
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        self.0();
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}
impl IAudioSessionNotification_Impl for Listener_Impl {
    fn OnSessionCreated(&self, _: Ref<IAudioSessionControl>) -> Result<()> {
        self.0();
        Ok(())
    }
}
impl IAudioSessionEvents_Impl for Listener_Impl {
    fn OnStateChanged(&self, _: AudioSessionState) -> Result<()> {
        self.0();
        Ok(())
    }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> Result<()> {
        self.0();
        Ok(())
    }
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Result<()> {
        Ok(())
    }
}

fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}
fn devices(e: &IMMDeviceEnumerator) -> Result<Vec<Device>> {
    unsafe {
        let c = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut out = vec![];
        for i in 0..c.GetCount()? {
            let d = c.Item(i)?;
            let p = d.OpenPropertyStore(STGM_READ)?;
            let key = PROPERTYKEY { fmtid: DEVPKEY_Device_FriendlyName.fmtid, pid: DEVPKEY_Device_FriendlyName.pid };
            let form = p.GetValue(&PKEY_AudioEndpoint_FormFactor).ok().and_then(|v| u32::try_from(&v).ok()).unwrap_or(1);
            out.push(Device { id: take(d.GetId()?), name: p.GetValue(&key)?.to_string(), headphones: matches!(form as i32, 3 | 5) });
        }
        Ok(out)
    }
}

type Control = (IAudioSessionControl2, ISimpleAudioVolume, String);
fn controls(d: &IMMDevice) -> Result<Vec<Control>> {
    unsafe {
        let m: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None)?;
        let l = m.GetSessionEnumerator()?;
        let mut out = vec![];
        for i in 0..l.GetCount()? {
            let c: IAudioSessionControl2 = l.GetSession(i)?.cast()?;
            if c.GetState()? == AudioSessionStateExpired {
                continue;
            }
            let exe = if c.IsSystemSoundsSession().0 == 0 { String::new() } else { c.GetProcessId().ok().and_then(process_path).unwrap_or_default() };
            if exe.is_empty() && c.IsSystemSoundsSession().0 != 0 {
                continue;
            }
            let v = c.cast()?;
            out.push((c, v, exe));
        }
        Ok(out)
    }
}
fn sessions(d: &IMMDevice) -> Vec<Session> {
    let mut out: Vec<Session> = vec![];
    for (c, v, exe) in controls(d).unwrap_or_default() {
        unsafe {
            let s = Session { exe, volume: v.GetMasterVolume().unwrap_or(1.0), muted: v.GetMute().is_ok_and(|m| m.as_bool()), playing: c.GetState().is_ok_and(|s| s == AudioSessionStateActive) };
            match out.iter_mut().find(|o| o.exe == s.exe) {
                Some(o) => o.playing |= s.playing,
                None => out.push(s),
            }
        }
    }
    out.sort_by_key(|s| (s.exe.is_empty(), !s.playing, s.exe.to_lowercase()));
    out
}

/// Tracks which programs use a microphone.
pub struct Ears {
    e: IMMDeviceEnumerator,
    listener: ComObject<Listener>,
    /// Our event subscriptions. Must be kept alive, and renewed on each call to `recording`.
    held: Vec<(IAudioSessionManager2, Vec<Control>)>,
}
impl Ears {
    /// `changed` is called on other threads and must return at once. After it, ask `recording` again.
    pub fn new(changed: impl Fn() + 'static) -> Result<Ears> {
        let ears = Ears { e: enumerator()?, listener: ComObject::new(Listener(Box::new(changed))), held: vec![] };
        unsafe { ears.e.RegisterEndpointNotificationCallback(&ears.listener.to_interface::<IMMNotificationClient>())? };
        Ok(ears)
    }
    /// Register before reading so we don't miss any events.
    pub fn recording(&mut self) -> Vec<String> {
        let (on_new, on_state): (IAudioSessionNotification, IAudioSessionEvents) = (self.listener.to_interface(), self.listener.to_interface());
        let mut out = vec![];
        unsafe {
            for (m, list) in self.held.drain(..) {
                let _ = m.UnregisterSessionNotification(&on_new);
                list.iter().for_each(|c| drop(c.0.UnregisterAudioSessionNotification(&on_state)));
            }
            let Ok(all) = self.e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) else { return out };
            for d in (0..all.GetCount().unwrap_or(0)).filter_map(|i| all.Item(i).ok()) {
                let Ok(m) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
                let _ = m.RegisterSessionNotification(&on_new);
                // Looks unused, but Windows only reports new sessions after we've counted the existing ones...
                let _ = m.GetSessionEnumerator().and_then(|l| l.GetCount());
                let list = controls(&d).unwrap_or_default();
                list.iter().for_each(|c| drop(c.0.RegisterAudioSessionNotification(&on_state)));
                out.extend(sessions(&d).into_iter().filter(|s| s.playing && !s.exe.is_empty()).map(|s| s.exe));
                self.held.push((m, list));
            }
        }
        out.sort();
        out.dedup();
        out
    }
}

/// Runs until the sender is dropped.
pub fn start(post: Post<Sound>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("sound", move || unsafe {
        let Ok(e) = enumerator() else { return };
        let refresh = || {
            let own = own.clone();
            Listener(Box::new(move || drop(own.send(Cmd::Refresh))))
        };
        let on_volume: IAudioEndpointVolumeCallback = refresh().into();
        let on_device: IMMNotificationClient = refresh().into();
        let _ = e.RegisterEndpointNotificationCallback(&on_device);
        let mut open: Option<(IMMDevice, IAudioEndpointVolume, String)> = None;
        let mut last = Sound::default();
        let mut watch = false;
        let mut next = Cmd::Refresh;
        // Taken from the queue, but not yet its turn.
        let mut kept = None;
        loop {
            let current = e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok();
            let id = current.as_ref().and_then(|d| d.GetId().ok()).map(take).unwrap_or_default();
            if open.as_ref().map_or("", |o| o.2.as_str()) != id {
                if let Some(o) = open.take() {
                    let _ = o.1.UnregisterControlChangeNotify(&on_volume);
                }
                if let Some(d) = current {
                    if let Ok(v) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        let _ = v.RegisterControlChangeNotify(&on_volume);
                        open = Some((d, v, id.clone()));
                    }
                }
            }
            if let Some((d, v, _)) = &open {
                match &next {
                    Cmd::Volume(x) => {
                        let _ = v.SetMasterVolumeLevelScalar(x.clamp(0.0, 1.0), std::ptr::null());
                        let _ = v.SetMute(*x <= 0.001, std::ptr::null());
                    }
                    Cmd::Step(n) => {
                        let now = v.GetMasterVolumeLevelScalar().unwrap_or(0.0);
                        let x = ((now * 100.0).round() + *n as f32) / 100.0;
                        let _ = v.SetMasterVolumeLevelScalar(x.clamp(0.0, 1.0), std::ptr::null());
                        let _ = v.SetMute(x <= 0.001, std::ptr::null());
                    }
                    Cmd::ToggleMute => {
                        let m = v.GetMute().is_ok_and(|m| m.as_bool());
                        let _ = v.SetMute(!m, std::ptr::null());
                    }
                    Cmd::Session(exe, x) => {
                        for (_, s, _) in controls(d).unwrap_or_default().iter().filter(|c| c.2 == *exe) {
                            let _ = s.SetMasterVolume(x.clamp(0.0, 1.0), std::ptr::null());
                            let _ = s.SetMute(false, std::ptr::null());
                        }
                    }
                    Cmd::SessionMute(exe, m) => {
                        for (_, s, _) in controls(d).unwrap_or_default().iter().filter(|c| c.2 == *exe) {
                            let _ = s.SetMute(*m, std::ptr::null());
                        }
                    }
                    _ => {}
                }
            }
            match &next {
                Cmd::Device(id) => {
                    if let Ok(p) = CoCreateInstance::<_, IPolicyConfig>(&POLICY, None, CLSCTX_ALL) {
                        let id = HSTRING::from(id);
                        for role in [eConsole, eMultimedia, eCommunications] {
                            let _ = p.SetDefaultEndpoint(PCWSTR(id.as_ptr()), role).ok();
                        }
                    }
                }
                Cmd::Watch(w) => watch = *w,
                _ => {}
            }
            let mut now = Sound { device: id, devices: devices(&e).unwrap_or_default(), ..Default::default() };
            if let Some((d, v, _)) = &open {
                now.volume = v.GetMasterVolumeLevelScalar().unwrap_or(0.0);
                now.muted = v.GetMute().is_ok_and(|m| m.as_bool());
                if watch {
                    now.sessions = sessions(d);
                }
            }
            if now != last {
                last = now.clone();
                post(now);
            }
            next = match kept.take() {
                Some(c) => c,
                None => match if watch { rx.recv_timeout(Duration::from_millis(900)) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } {
                    Ok(c) => c,
                    Err(RecvTimeoutError::Timeout) => Cmd::Refresh,
                    Err(_) => break,
                },
            };
            // A dragged slider sends many values; only the latest matters.
            while let Ok(c) = rx.try_recv() {
                match (&next, &c) {
                    (_, Cmd::Refresh) => {}
                    (Cmd::Refresh, _) | (Cmd::Volume(_), Cmd::Volume(_)) => next = c,
                    (Cmd::Session(a, _), Cmd::Session(b, _)) if a == b => next = c,
                    (Cmd::Step(a), Cmd::Step(b)) => next = Cmd::Step(a + b),
                    _ => {
                        kept = Some(c);
                        break;
                    }
                }
            }
        }
        let _ = e.UnregisterEndpointNotificationCallback(&on_device);
    });
    tx
}
pub const BANDS: usize = 5;
static LISTENING: AtomicU32 = AtomicU32::new(0);

/// Listen to what `app` plays and report how loud each band is: about 30 times a second, and at once when one of them
/// jumps, so that whatever moves to it is not late. `app` is the name the player has in the media controls.
/// Only the loudness leaves this function; the sound itself is thrown away.
pub fn listen(app: String, post: Post<[f32; BANDS]>) {
    let me = LISTENING.fetch_add(1, Relaxed) + 1;
    crate::util::thread("levels", move || {
        let mut flat = true;
        while LISTENING.load(Relaxed) == me {
            // The output may change or vanish; start over with whatever is there.
            let _ = capture(me, &app, &post, &mut flat);
            if LISTENING.load(Relaxed) != me {
                break;
            }
            if !flat {
                post([0.0; BANDS]);
                flat = true;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}
pub fn stop_listening() {
    LISTENING.fetch_add(1, Relaxed);
}

/// The output that `app` plays on. Many players hide behind a name that says nothing, and then it is the usual output,
/// or the loudest one if the usual one is silent.
fn output_of(e: &IMMDeviceEnumerator, app: &str) -> Result<IMMDevice> {
    unsafe {
        let usual = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let all = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        if all.GetCount()? < 2 {
            return Ok(usual);
        }
        let mut best = (rank(app, &sessions(&usual), peak(&usual), true), usual);
        for d in (0..all.GetCount()?).filter_map(|i| all.Item(i).ok()) {
            let r = rank(app, &sessions(&d), peak(&d), false);
            if r > best.0 {
                best = (r, d);
            }
        }
        Ok(best.1)
    }
}
fn peak(d: &IMMDevice) -> f32 {
    unsafe { d.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None).and_then(|m| m.GetPeakValue()).unwrap_or(0.0) }
}
/// The player itself, then the usual output with any sound at all, then the loudest.
fn rank(app: &str, playing: &[Session], peak: f32, usual: bool) -> (bool, bool, f32) {
    let app = app.to_lowercase();
    let its = |s: &Session| {
        let stem = std::path::Path::new(&s.exe).file_stem().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        s.playing && stem.len() > 2 && app.contains(&stem)
    };
    (playing.iter().any(its), usual && peak > 0.0, peak)
}

const N: usize = 1024;
fn capture(me: u32, app: &str, post: &Post<[f32; BANDS]>, flat: &mut bool) -> Result<()> {
    unsafe {
        let e = enumerator()?;
        let d = output_of(&e, app)?;
        let here = take(d.GetId()?);
        let c: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
        let f = c.GetMixFormat()?;
        let (channels, rate, bits) = ((*f).nChannels as usize, (*f).nSamplesPerSec as f32, (*f).wBitsPerSample);
        // To be woken by every packet, where that works.
        let open = |c: &IAudioClient, more: u32| c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | more, 2_000_000, 0, f, None);
        let woken = || -> Result<Owned<HANDLE>> {
            open(&c, AUDCLNT_STREAMFLAGS_EVENTCALLBACK)?;
            let e = Owned::new(CreateEventW(None, false, false, None)?);
            c.SetEventHandle(*e)?;
            Ok(e)
        };
        let (c, event) = match woken() {
            Ok(e) => (c.clone(), Some(e)),
            Err(_) => {
                // A client that has failed cannot be used again.
                let c: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
                let r = open(&c, 0);
                if r.is_err() {
                    CoTaskMemFree(Some(f as _));
                }
                r?;
                (c, None)
            }
        };
        CoTaskMemFree(Some(f as _));
        // The shared mix is always 32-bit float.
        if bits != 32 || channels == 0 {
            return Ok(());
        }
        let cap: IAudioCaptureClient = c.GetService()?;
        c.Start()?;
        let mut ring = vec![0f32; N];
        let mut at = 0;
        let mut out = [0f32; BANDS];
        let mut quiet = 0u32;
        let mut silent_since = Instant::now();
        let (mut told, mut told_at, mut before) = (out, Instant::now(), Instant::now());
        while LISTENING.load(Relaxed) == me {
            // Every packet, about each 10 ms. In silence none come.
            match &event {
                Some(e) => _ = WaitForSingleObject(**e, 33),
                None => std::thread::sleep(Duration::from_millis(15)),
            }
            if LISTENING.load(Relaxed) != me {
                break;
            }
            let (mut any, mut came) = (false, false);
            while cap.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                cap.GetBuffer(&mut p, &mut n, &mut flags, None, None)?;
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null();
                for i in 0..n as usize {
                    let s = if silent { 0.0 } else { (0..channels).map(|k| *(p as *const f32).add(i * channels + k)).sum::<f32>() / channels as f32 };
                    ring[at] = s;
                    at = (at + 1) % N;
                }
                any |= n > 0 && !silent;
                came |= n > 0;
                cap.ReleaseBuffer(n)?;
            }
            // Being early is not silence. That is when nothing has come for a while.
            if !came && before.elapsed() < Duration::from_millis(45) {
                continue;
            }
            let dt = before.elapsed().as_secs_f32();
            before = Instant::now();
            let now = if any { bands(&ring, at, rate) } else { [0.0; BANDS] };
            for (o, n) in out.iter_mut().zip(now) {
                // Up at once, down gently.
                *o = if n > *o { *o + (n - *o) * 0.8 } else { n + (*o - n) * (-dt / 0.15).exp() };
            }
            let jumps = out.iter().zip(&told).any(|(o, t)| o - t > 0.05);
            if !jumps && told_at.elapsed() < Duration::from_millis(30) {
                continue;
            }
            (told, told_at) = (out, Instant::now());
            if out.iter().all(|v| *v < 0.01) {
                (quiet, out) = (quiet.saturating_add(1), [0.0; BANDS]);
            } else {
                (quiet, silent_since) = (0, Instant::now());
            }
            if quiet < 4 && LISTENING.load(Relaxed) == me {
                *flat = out == [0.0; BANDS];
                post(out);
            }
            // Nothing to hear for two seconds: is it playing somewhere else by now?
            if silent_since.elapsed() > Duration::from_secs(2) {
                silent_since = Instant::now();
                if take(output_of(&e, app)?.GetId()?) != here {
                    break;
                }
            }
        }
        c.Stop()
    }
}

fn bands(ring: &[f32], at: usize, rate: f32) -> [f32; BANDS] {
    let mut re: Vec<f32> = (0..N).map(|i| ring[(at + i) % N] * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos())).collect();
    let mut im = vec![0f32; N];
    fft(&mut re, &mut im);
    const EDGES: [f32; BANDS + 1] = [50.0, 160.0, 400.0, 1000.0, 3000.0, 10000.0];
    std::array::from_fn(|b| {
        let i = |hz: f32| ((hz * N as f32 / rate) as usize).clamp(1, N / 2 - 1);
        let (lo, hi) = (i(EDGES[b]), i(EDGES[b + 1]).max(i(EDGES[b]) + 1));
        let peak = (lo..hi).map(|k| re[k].hypot(im[k])).fold(0.0, f32::max) / (N as f32 / 4.0);
        // Music gets quieter towards the treble; lift it so that all bars dance.
        let db = 20.0 * (peak * (1.0 + b as f32 * 0.9)).max(1e-6).log10();
        ((db + 52.0) / 46.0).clamp(0.0, 1.0)
    })
}
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let (ws, wc) = (-std::f32::consts::TAU / len as f32).sin_cos();
        for s in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in s..s + len / 2 {
                let m = k + len / 2;
                let (tr, ti) = (re[m] * cr - im[m] * ci, re[m] * ci + im[m] * cr);
                (re[m], im[m]) = (re[k] - tr, im[k] - ti);
                re[k] += tr;
                im[k] += ti;
                (cr, ci) = (cr * wc - ci * ws, cr * ws + ci * wc);
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_tone_lights_up_its_band() {
        for (hz, band) in [(90.0, 0), (250.0, 1), (700.0, 2), (2000.0, 3), (6000.0, 4)] {
            let ring: Vec<f32> = (0..N).map(|i| (std::f32::consts::TAU * hz * i as f32 / 48000.0).sin() * 0.5).collect();
            let b = bands(&ring, 0, 48000.0);
            let top = (0..BANDS).max_by(|x, y| b[*x].total_cmp(&b[*y])).unwrap();
            assert_eq!(top, band, "{hz} Hz: {b:?}");
        }
        assert!(bands(&vec![0.0; N], 0, 48000.0).iter().all(|v| *v == 0.0));
    }
    #[test]
    fn the_player_decides_which_output() {
        let s = |exe: &str, playing| Session { exe: exe.into(), volume: 1.0, muted: false, playing };
        let spotify = [s(r"C:\Apps\Spotify\Spotify.exe", true)];
        let game = [s(r"C:\Games\game.exe", true)];
        let app = "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify";
        assert!(rank(app, &spotify, 0.1, false) > rank(app, &game, 0.9, true));
        // Paused there, or a name that says nothing.
        assert!(rank(app, &[s("Spotify.exe", false)], 0.0, false) < rank(app, &game, 0.9, true));
        assert!(rank("308046B0AF4A39CB", &spotify, 0.9, false) < rank("308046B0AF4A39CB", &game, 0.1, true));
        assert!(rank("308046B0AF4A39CB", &spotify, 0.9, false) > rank("308046B0AF4A39CB", &[], 0.0, true));
    }
}
