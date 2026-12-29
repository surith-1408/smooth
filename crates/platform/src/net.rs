//! Connection, Wi-Fi networks, Bluetooth.
use crate::pair::{self, Near};
use crate::{headset, Post};
pub use smooth_core::bluetooth::Bluetooth;
use smooth_core::bluetooth::{address, devices, kind, Level, Paired};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Devices::Bluetooth::*;
use windows::Devices::Enumeration::*;
use windows::Devices::Radios::*;
use windows::Networking::Connectivity::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::WiFi::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Wifi {
    pub ssid: String,
    /// 0–100.
    pub signal: u32,
    pub secure: bool,
    pub known: bool,
    pub connected: bool,
    /// What Windows calls it; not always the name of the network.
    pub profile: String,
}
/// What a Bluetooth device was asked to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asked {
    pub device: u128,
    pub connect: bool,
    /// It has not done it.
    pub failed: bool,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Net {
    pub online: bool,
    /// Name of the connection; the network's name on Wi-Fi.
    pub name: String,
    pub wireless: bool,
    /// 0–4.
    pub bars: u8,
    /// `None`: this computer has no such radio.
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    pub networks: Vec<Wifi>,
    pub scanning: bool,
    /// Windows wants the location permission before it lists networks.
    pub blocked: bool,
    /// The network that could not be joined last time.
    pub failed: Option<String>,
    pub devices: Vec<Bluetooth>,
    /// What they have not done yet, or not at all.
    pub asked: Vec<Asked>,
    /// Devices that could be paired, and whether more are being looked for.
    pub near: Vec<Near>,
    pub seeking: bool,
    /// The one that is being paired, and the one with which it did not work last time.
    pub pairing: Option<String>,
    pub missed: Option<String>,
    /// The number to compare with the one on the device, or, if not asked about, to type there.
    pub pin: Option<(String, bool)>,
}
impl Net {
    pub fn asked(&self, d: &Bluetooth) -> Option<Asked> {
        self.asked.iter().find(|a| a.device == d.container).copied()
    }
    fn listed(&mut self, devices: Vec<Bluetooth>) {
        // Done, or it has come or gone by itself since.
        self.asked.retain(|a| !devices.iter().any(|d| d.container == a.device && d.connected == a.connect));
        self.devices = devices;
    }
    fn ask(&mut self, device: u128, connect: bool) {
        self.asked.retain(|a| a.device != device);
        self.asked.push(Asked { device, connect, failed: false });
    }
    /// It has not done it in time. A late answer to an earlier question changes nothing.
    fn in_vain(&mut self, device: u128, connect: bool) {
        for a in self.asked.iter_mut().filter(|a| a.device == device && a.connect == connect) {
            a.failed = true;
        }
    }
}
#[derive(Clone, Debug)]
pub enum Cmd {
    Refresh,
    /// Look around for Wi-Fi networks.
    Scan,
    Scanned(Instant),
    /// List paired Bluetooth devices.
    Devices,
    WifiPower(bool),
    BluetoothPower(bool),
    /// Connect a paired device, or let it go.
    Ask(u128, bool),
    /// See whether it has done that; so many looks are left.
    Asked(u128, bool, u8),
    /// Look for new devices. Unless somebody asked for it, not while one is connected: its music could stumble.
    Seek(bool),
    /// The search has seen everything there is, or nobody looks any more.
    SeekEnd(bool),
    Found(Near),
    Pair(String),
    Pin(String, String, bool),
    /// Whether the numbers are the same.
    Answer(bool),
    Paired(String, bool),
    Connect(String, Option<String>),
    /// See whether joining this network has worked; so many looks are left, and whether to forget on failure.
    Check(String, u8, bool),
    Disconnect,
}

fn radio(kind: RadioKind) -> Option<Radio> {
    Radio::GetRadiosAsync().ok()?.join().ok()?.into_iter().find(|r| r.Kind().is_ok_and(|k| k == kind))
}
fn power(kind: RadioKind, on: bool) {
    let _ = Radio::RequestAccessAsync().and_then(|a| a.join());
    if let Some(r) = radio(kind) {
        let _ = r.SetStateAsync(if on { RadioState::On } else { RadioState::Off }).and_then(|a| a.join());
    }
}

fn status(n: &mut Net) {
    (n.online, n.name, n.wireless, n.bars) = (false, String::new(), false, 0);
    let Ok(p) = NetworkInformation::GetInternetConnectionProfile() else { return };
    n.online = p.GetNetworkConnectivityLevel().is_ok_and(|l| l == NetworkConnectivityLevel::InternetAccess);
    n.wireless = p.IsWlanConnectionProfile().unwrap_or(false);
    n.name = p.ProfileName().map(|s| s.to_string()).unwrap_or_default();
    n.bars = p.GetSignalBars().and_then(|b| b.Value()).unwrap_or(4).min(4);
}

struct Entry {
    wifi: Wifi,
    auth: DOT11_AUTH_ALGORITHM,
    cipher: DOT11_CIPHER_ALGORITHM,
}
struct Wlan {
    handle: HANDLE,
    interface: GUID,
}
impl Wlan {
    fn open() -> Option<Wlan> {
        unsafe {
            let (mut v, mut h) = (0, HANDLE::default());
            if WlanOpenHandle(2, None, &mut v, &mut h) != 0 {
                return None;
            }
            let mut l = std::ptr::null_mut();
            let mut w = Wlan { handle: h, interface: GUID::zeroed() };
            if WlanEnumInterfaces(h, None, &mut l) != 0 || l.is_null() {
                return None;
            }
            let ifaces = std::slice::from_raw_parts((*l).InterfaceInfo.as_ptr(), (*l).dwNumberOfItems as usize);
            let picked = ifaces
                .iter()
                .find(|i| i.isState == wlan_interface_state_connected)
                .or_else(|| ifaces.iter().find(|i| i.isState != wlan_interface_state_not_ready))
                .or_else(|| ifaces.first())
                .map(|i| i.InterfaceGuid);
            WlanFreeMemory(l as _);
            picked.map(|interface| {
                w.interface = interface;
                w
            })
        }
    }
    fn entries(&self) -> std::result::Result<Vec<Entry>, u32> {
        unsafe {
            let mut l = std::ptr::null_mut();
            let r = WlanGetAvailableNetworkList(self.handle, &self.interface, 0, None, &mut l);
            if r != 0 || l.is_null() {
                return Err(r);
            }
            let mut out: Vec<Entry> = vec![];
            for n in std::slice::from_raw_parts((*l).Network.as_ptr(), (*l).dwNumberOfItems as usize) {
                let s = &n.dot11Ssid;
                let ssid = String::from_utf8_lossy(&s.ucSSID[..(s.uSSIDLength as usize).min(32)]).into_owned();
                if ssid.is_empty() {
                    continue;
                }
                let w = Wifi {
                    ssid,
                    signal: n.wlanSignalQuality,
                    secure: n.bSecurityEnabled.as_bool(),
                    known: n.dwFlags & 2 != 0,
                    connected: n.dwFlags & 1 != 0,
                    profile: crate::util::text(&n.strProfileName),
                };
                match out.iter_mut().find(|o| o.wifi.ssid == w.ssid) {
                    Some(o) => {
                        if (!o.wifi.secure && w.secure) || (w.secure == o.wifi.secure && w.signal > o.wifi.signal) {
                            o.auth = n.dot11DefaultAuthAlgorithm;
                            o.cipher = n.dot11DefaultCipherAlgorithm;
                        }
                        o.wifi.signal = o.wifi.signal.max(w.signal);
                        o.wifi.known |= w.known;
                        // Two different ones can have the same name. Better to ask for a password in vain.
                        o.wifi.secure |= w.secure;
                        if o.wifi.profile.is_empty() {
                            o.wifi.profile = w.profile;
                        }
                        o.wifi.connected |= w.connected;
                    }
                    None => out.push(Entry { wifi: w, auth: n.dot11DefaultAuthAlgorithm, cipher: n.dot11DefaultCipherAlgorithm }),
                }
            }
            WlanFreeMemory(l as _);
            out.sort_by_key(|e| (!e.wifi.connected, !e.wifi.known, std::cmp::Reverse(e.wifi.signal)));
            Ok(out)
        }
    }
    fn read(&self, net: &mut Net) {
        match self.list() {
            Ok(l) => (net.networks, net.blocked) = (l, false),
            Err(e) => net.blocked = e == ERROR_ACCESS_DENIED.0,
        }
    }
    fn list(&self) -> std::result::Result<Vec<Wifi>, u32> {
        self.entries().map(|v| v.into_iter().map(|e| e.wifi).collect())
    }
    /// `Some(forget_on_fail)` when a connection attempt started.
    fn connect(&self, ssid: &str, password: Option<&str>) -> Option<bool> {
        let entries = self.entries().unwrap_or_default();
        // Gone since the list was shown.
        let e = entries.iter().find(|e| e.wifi.ssid == ssid)?;
        let save = |xml: String, replace: bool| unsafe {
            let mut why = 0;
            WlanSetProfile(self.handle, &self.interface, 0, &HSTRING::from(xml), None, replace, None, &mut why) == 0
        };
        let (name, forget_on_fail) = match password {
            Some(p) => {
                let xml = profile_for(ssid, p, e.auth, e.cipher)?;
                if !save(xml, true) {
                    return None;
                }
                (ssid, !e.wifi.known)
            }
            None if e.wifi.known => (e.wifi.profile.as_str(), false),
            None if !e.wifi.secure => {
                let xml = profile_for(ssid, "", e.auth, e.cipher)?;
                if !save(xml, false) {
                    return None;
                }
                (ssid, false)
            }
            None => return None,
        };
        let name = HSTRING::from(name);
        let c = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(name.as_ptr()), dot11BssType: dot11_BSS_type_any, ..Default::default() };
        if unsafe { WlanConnect(self.handle, &self.interface, &c, None) } != 0 {
            if forget_on_fail {
                self.forget(ssid);
            }
            return None;
        }
        Some(forget_on_fail)
    }
    fn forget(&self, profile: &str) {
        unsafe {
            WlanDeleteProfile(self.handle, &self.interface, &HSTRING::from(profile), None);
        }
    }
}
impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.handle, None);
        }
    }
}

// WlanScan returns before Windows has a new list. Keep the handle until the
// answer, without holding up requests to join a network or switch Wi-Fi off.
struct Scan {
    // Dropped first: WlanCloseHandle waits for callbacks using `notice`.
    wlan: Wlan,
    notice: Arc<Notice>,
}
struct Notice {
    interface: GUID,
    until: Instant,
    tx: Sender<Cmd>,
}
unsafe extern "system" fn scanned(data: *mut L2_NOTIFICATION_DATA, context: *mut std::ffi::c_void) {
    let (Some(d), Some(n)) = (unsafe { data.as_ref() }, unsafe { context.cast::<Notice>().as_ref() }) else { return };
    if d.NotificationSource != WLAN_NOTIFICATION_SOURCE_ACM || d.InterfaceGuid != n.interface {
        return;
    }
    let code = WLAN_NOTIFICATION_ACM(d.NotificationCode as i32);
    if code == wlan_notification_acm_scan_complete || code == wlan_notification_acm_scan_fail {
        let _ = n.tx.send(Cmd::Scanned(n.until));
    }
}
impl Scan {
    fn start(wlan: Wlan, tx: Sender<Cmd>) -> Option<Self> {
        let notice = Arc::new(Notice { interface: wlan.interface, until: Instant::now() + Duration::from_secs(4), tx });
        let scan = Self { wlan, notice };
        let w = &scan.wlan;
        unsafe {
            // If notifications are unavailable the deadline still gives us one fresh read.
            WlanRegisterNotification(w.handle, WLAN_NOTIFICATION_SOURCE_ACM, false, Some(scanned), Some(Arc::as_ptr(&scan.notice).cast()), None, None);
            (WlanScan(w.handle, &w.interface, None, None, None) == 0).then_some(scan)
        }
    }
    fn next(rx: &Receiver<Cmd>, until: Option<Instant>) -> Option<Cmd> {
        let Some(until) = until else { return rx.recv().ok() };
        match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(c) => Some(c),
            Err(RecvTimeoutError::Timeout) => Some(Cmd::Scanned(until)),
            Err(RecvTimeoutError::Disconnected) => None,
        }
    }
}

fn profile_for(ssid: &str, password: &str, auth: DOT11_AUTH_ALGORITHM, cipher: DOT11_CIPHER_ALGORITHM) -> Option<String> {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let enc = if cipher == DOT11_CIPHER_ALGO_TKIP { "TKIP" } else { "AES" };
    let (auth_name, enc_name, mode, has_key) = match auth {
        DOT11_AUTH_ALGO_80211_OPEN => ("open", "none", "manual", false),
        DOT11_AUTH_ALGO_WPA3_SAE => ("WPA3SAE", "AES", "auto", true),
        DOT11_AUTH_ALGO_RSNA_PSK => ("WPA2PSK", enc, "auto", true),
        DOT11_AUTH_ALGO_WPA_PSK => ("WPAPSK", enc, "auto", true),
        _ => return None,
    };
    if has_key && password.is_empty() {
        return None;
    }
    let key = if has_key { format!("<sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>", esc(password)) } else { String::new() };
    // Anybody can put up an open network with the same name, so those are never joined unasked.
    let s = esc(ssid);
    // By the name alone Windows only finds networks with plain English letters in it.
    let hex: String = ssid.bytes().map(|b| format!("{b:02X}")).collect();
    Some(format!("<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{s}</name><SSIDConfig><SSID><hex>{hex}</hex><name>{s}</name></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>{mode}</connectionMode><MSM><security><authEncryption><authentication>{auth_name}</authentication><encryption>{enc_name}</encryption><useOneX>false</useOneX></authEncryption>{key}</security></MSM></WLANProfile>"))
}

const CONNECTED: &HSTRING = h!("System.Devices.Aep.IsConnected");
fn property<T: RuntimeType + 'static>(p: &windows_collections::IMapView<HSTRING, IInspectable>, name: &HSTRING) -> Option<T> {
    p.Lookup(name).ok()?.cast::<windows::Foundation::IReference<T>>().ok()?.Value().ok()
}
fn names(all: &[&HSTRING]) -> windows_collections::IIterable<HSTRING> {
    all.iter().map(|n| (*n).clone()).collect::<Vec<_>>().into()
}
/// Both sorts of Bluetooth, and which devices are paired with each.
fn sorts() -> [(bool, Result<HSTRING>); 2] {
    [(false, BluetoothDevice::GetDeviceSelectorFromPairingState(true)), (true, BluetoothLEDevice::GetDeviceSelectorFromPairingState(true))]
}

fn paired() -> Vec<Bluetooth> {
    const DEVICE: &HSTRING = h!("System.Devices.Aep.ContainerId");
    const MAJOR: &HSTRING = h!("System.Devices.Aep.Bluetooth.Cod.Major");
    const MINOR: &HSTRING = h!("System.Devices.Aep.Bluetooth.Cod.Minor");
    const APPEARANCE: &HSTRING = h!("System.Devices.Aep.Bluetooth.Le.Appearance");
    let ask = |low_energy: bool, selector: Result<HSTRING>| -> Result<Vec<Paired>> {
        let all = DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(&selector?, &names(&[CONNECTED, DEVICE, MAJOR, MINOR, APPEARANCE]))?.join()?;
        let one = |d: DeviceInformation| {
            let p = d.Properties().ok()?;
            let class = property(&p, MAJOR).zip(property(&p, MINOR));
            Some(Paired {
                name: d.Name().ok()?.to_string(),
                connected: property(&p, CONNECTED).unwrap_or(false),
                low_energy,
                container: property::<GUID>(&p, DEVICE).map_or(0, |g| g.to_u128()),
                kind: kind(class, property(&p, APPEARANCE)),
            })
        };
        Ok(all.into_iter().filter_map(one).collect())
    };
    let all: Vec<Paired> = sorts().into_iter().flat_map(|(le, s)| ask(le, s).unwrap_or_default()).collect();
    let levels = if all.iter().any(|d| d.connected) { levels().unwrap_or_default() } else { vec![] };
    let sound: Vec<_> = headset::ends().iter().map(|e| (e.of, e.open)).collect();
    devices(all, &levels, &sound)
}
/// Where a paired device is to be found with classic Bluetooth.
fn addresses(device: u128) -> Vec<u64> {
    const DEVICE: &HSTRING = h!("System.Devices.Aep.ContainerId");
    const ADDRESS: &HSTRING = h!("System.Devices.Aep.DeviceAddress");
    let all = |s: HSTRING| DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(&s, &names(&[DEVICE, ADDRESS]))?.join();
    let one = |d: DeviceInformation| {
        let p = d.Properties().ok()?;
        (property::<GUID>(&p, DEVICE)?.to_u128() == device).then(|| address(&property::<HSTRING>(&p, ADDRESS)?.to_string()))?
    };
    BluetoothDevice::GetDeviceSelectorFromPairingState(true).and_then(all).map(|v| v.into_iter().filter_map(one).collect()).unwrap_or_default()
}
/// With how many looks left a device that still has not let go is cut off.
const LET_GO: u8 = 11;
fn hang_up(device: u128) -> bool {
    addresses(device).into_iter().fold(false, |any, a| headset::hang_up(a) | any)
}
/// What Windows knows about batteries hangs on the devices its drivers have made: of headsets, and of what has the battery
/// service, which it reads by itself. Nothing is asked of the device.
fn levels() -> Result<Vec<Level>> {
    const BATTERY: &HSTRING = h!("{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2");
    const DEVICE: &HSTRING = h!("System.Devices.ContainerId");
    let all =
        DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(h!("System.Devices.DeviceInstanceId:~<\"BTH\""), &names(&[BATTERY, DEVICE]), DeviceInformationKind::Device)?.join()?;
    let one = |d: DeviceInformation| {
        let p = d.Properties().ok()?;
        Some(Level { percent: property(&p, BATTERY)?, name: d.Name().ok()?.to_string(), container: property::<GUID>(&p, DEVICE).map_or(0, |g| g.to_u128()) })
    };
    Ok(all.into_iter().filter_map(one).collect())
}

pub fn start(post: Post<Net>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("network", move || {
        let send = own.clone();
        let _ = NetworkInformation::NetworkStatusChanged(&NetworkStatusChangedEventHandler::new(move |_| {
            let _ = send.send(Cmd::Refresh);
            Ok(())
        }));
        for kind in [RadioKind::WiFi, RadioKind::Bluetooth] {
            if let Some(r) = radio(kind) {
                let send = own.clone();
                let _ = r.StateChanged(&windows::Foundation::TypedEventHandler::new(move |_, _| {
                    let _ = send.send(Cmd::Refresh);
                    Ok(())
                }));
                // Keep it: the event dies with the object.
                std::mem::forget(r);
            }
        }
        let mut net = Net::default();
        // The search for new devices, everything it has found, and what one of them asks.
        let (mut search, mut near, question): (Option<pair::Search>, Vec<Near>, _) = (None, vec![], pair::Question::default());
        let mut pending: Option<Scan> = None;
        let mut last = None;
        let mut cmd = Cmd::Refresh;
        loop {
            let scan = matches!(cmd, Cmd::Scan);
            let mut devices = matches!(cmd, Cmd::Devices | Cmd::Seek(_) | Cmd::Paired(..));
            // They come by the dozen, and change nothing else.
            let small = matches!(cmd, Cmd::Found(_) | Cmd::Pin(..) | Cmd::Answer(_) | Cmd::SeekEnd(_));
            match cmd {
                Cmd::Scanned(until) => {
                    // An answer can arrive just after its timeout, even during another scan.
                    if let Some(done) = pending.take_if(|s| s.notice.until == until) {
                        done.wlan.read(&mut net);
                    }
                }
                Cmd::WifiPower(on) => power(RadioKind::WiFi, on),
                Cmd::BluetoothPower(on) => {
                    power(RadioKind::Bluetooth, on);
                    net.asked.clear();
                    devices = true;
                }
                Cmd::Ask(device, connect) => {
                    net.ask(device, connect);
                    // The driver may keep us waiting for its answer.
                    post(net.clone());
                    let left = match headset::ask(device, connect) {
                        true => LET_GO + 3,
                        // Not every driver can be asked to let go. The radio can.
                        false if !connect && hang_up(device) => LET_GO - 1,
                        false => 0,
                    };
                    later(&own, 600, Cmd::Asked(device, connect, left));
                }
                Cmd::Asked(device, connect, left) => {
                    let done = headset::ends().iter().any(|e| e.of == device && e.open) == connect;
                    // The driver has had its time. Only once, and not if it is wanted again since.
                    let wanted = net.asked.iter().any(|a| a.device == device && a.connect == connect && !a.failed);
                    if !done && !connect && wanted && left == LET_GO {
                        hang_up(device);
                    }
                    if !done && left > 0 {
                        later(&own, 800, Cmd::Asked(device, connect, left - 1));
                    } else {
                        if !done {
                            net.in_vain(device, connect);
                        }
                        devices = true;
                    }
                }
                Cmd::Seek(asked) => {
                    if asked || !paired().iter().any(|d| d.connected) {
                        near.clear();
                        search = pair::Search::start(&own).ok();
                    }
                }
                Cmd::SeekEnd(all) => {
                    search = None;
                    if !all {
                        // Whoever could compare the numbers has left.
                        net.pin = None;
                        question.answer(false);
                    }
                }
                Cmd::Found(n) => pair::add(&mut near, n),
                Cmd::Pair(id) => {
                    // Looking around gets in the way of it.
                    search = None;
                    (net.missed, net.pin, net.pairing) = (None, None, Some(id.clone()));
                    pair::pair(&own, id, &question);
                }
                Cmd::Pin(id, pin, ask) => {
                    if net.pairing.as_ref() == Some(&id) {
                        net.pin = Some((pin, ask));
                    }
                }
                Cmd::Answer(yes) => {
                    net.pin = None;
                    question.answer(yes);
                }
                Cmd::Paired(id, ok) => {
                    (net.pairing, net.pin) = (None, None);
                    if ok {
                        near.retain(|n| n.id != id);
                        // It connects by itself, a little later.
                        for ms in [1500, 4000, 8000] {
                            later(&own, ms, Cmd::Devices);
                        }
                    } else {
                        net.missed = Some(id);
                    }
                }
                Cmd::Connect(ssid, pw) => {
                    net.failed = None;
                    match Wlan::open().and_then(|w| w.connect(&ssid, pw.as_deref())) {
                        Some(forget_on_fail) => later(&own, 1500, Cmd::Check(ssid, 10, forget_on_fail)),
                        None => net.failed = Some(ssid),
                    }
                    later(&own, 2500, Cmd::Scan);
                }
                Cmd::Check(ssid, left, forget_on_fail) => {
                    if let Some(w) = Wlan::open() {
                        let on = w.list().is_ok_and(|l| l.iter().any(|w| w.ssid == ssid && w.connected));
                        if on {
                            later(&own, 0, Cmd::Scan);
                        } else if left > 0 {
                            later(&own, 1500, Cmd::Check(ssid, left - 1, forget_on_fail));
                        } else {
                            // A wrong password must not stay, or nobody would be asked for the right one.
                            if forget_on_fail {
                                w.forget(&ssid);
                            }
                            net.failed = Some(ssid);
                            later(&own, 0, Cmd::Scan);
                        }
                    }
                }
                Cmd::Disconnect => unsafe {
                    if let Some(w) = Wlan::open() {
                        WlanDisconnect(w.handle, &w.interface, None);
                    }
                },
                _ => {}
            }
            if !small {
                status(&mut net);
                let on = |k| radio(k).map(|r| r.State().is_ok_and(|s| s == RadioState::On));
                (net.wifi, net.bluetooth) = (on(RadioKind::WiFi), on(RadioKind::Bluetooth));
                if net.wifi != Some(true) {
                    pending = None;
                } else if scan && pending.is_none() {
                    if let Some(w) = Wlan::open() {
                        w.read(&mut net);
                        if !net.blocked {
                            pending = Scan::start(w, own.clone());
                        }
                    }
                }
            }
            net.scanning = pending.is_some();
            if net.bluetooth != Some(true) {
                net.listed(vec![]);
                near.clear();
                search = None;
            } else if devices {
                net.listed(paired());
            }
            net.seeking = search.is_some();
            net.near = pair::worth(&near, &net.devices);
            if last.as_ref() != Some(&net) {
                last = Some(net.clone());
                post(net.clone());
            }
            let Some(c) = Scan::next(&rx, pending.as_ref().map(|s| s.notice.until)) else { break };
            cmd = c;
        }
    });
    tx
}
fn later(tx: &Sender<Cmd>, ms: u64, c: Cmd) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(ms));
        let _ = tx.send(c);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_again_only_when_our_adapter_finishes_scanning() {
        let (tx, rx) = channel();
        let n = Notice { interface: GUID::from_u128(1), until: Instant::now(), tx };
        let notify = |interface, code: WLAN_NOTIFICATION_ACM| {
            let mut data = L2_NOTIFICATION_DATA { NotificationSource: WLAN_NOTIFICATION_SOURCE_ACM, NotificationCode: code.0 as u32, InterfaceGuid: interface, ..Default::default() };
            unsafe { scanned(&mut data, std::ptr::from_ref(&n).cast_mut().cast()) };
        };
        notify(GUID::from_u128(2), wlan_notification_acm_scan_complete);
        notify(n.interface, wlan_notification_acm_connection_complete);
        assert!(rx.try_recv().is_err());
        for code in [wlan_notification_acm_scan_complete, wlan_notification_acm_scan_fail] {
            notify(n.interface, code);
            assert!(matches!(rx.try_recv(), Ok(Cmd::Scanned(t)) if t == n.until));
        }
    }

    #[test]
    fn a_missing_notification_leaves_other_requests_free_and_still_updates_the_list() {
        let (tx, rx) = channel();
        tx.send(Cmd::Disconnect).unwrap();
        assert!(matches!(Scan::next(&rx, Some(Instant::now() + Duration::from_secs(4))), Some(Cmd::Disconnect)));
        let until = Instant::now();
        assert!(matches!(Scan::next(&rx, Some(until)), Some(Cmd::Scanned(t)) if t == until));
    }
    #[test]
    fn names_are_also_given_as_bytes() {
        for (name, hex) in [("Cafe 1", "436166652031"), ("Eylül", "45796CC3BC6C"), ("Łódź", "C581C3B364C5BA"), ("Дом", "D094D0BED0BC"), ("家", "E5AEB6"), ("📱", "F09F93B1")] {
            let p = profile_for(name, "secret", DOT11_AUTH_ALGO_RSNA_PSK, DOT11_CIPHER_ALGO_CCMP).unwrap();
            assert!(p.contains(&format!("<SSID><hex>{hex}</hex><name>{name}</name></SSID>")), "{name}");
        }
    }
    #[test]
    fn open_profile() {
        let p = profile_for("open", "", DOT11_AUTH_ALGO_80211_OPEN, DOT11_CIPHER_ALGO_NONE).unwrap();
        assert!(
            p.contains("<authentication>open</authentication>") && p.contains("<encryption>none</encryption>") && p.contains("<connectionMode>manual</connectionMode>") && !p.contains("sharedKey")
        );
    }
    #[test]
    fn wpa2_and_wpa_profiles() {
        let wpa2_aes = profile_for("home", "secret", DOT11_AUTH_ALGO_RSNA_PSK, DOT11_CIPHER_ALGO_CCMP).unwrap();
        assert!(
            wpa2_aes.contains("<authentication>WPA2PSK</authentication>")
                && wpa2_aes.contains("<encryption>AES</encryption>")
                && wpa2_aes.contains("<connectionMode>auto</connectionMode>")
                && wpa2_aes.contains("<keyMaterial>secret</keyMaterial>")
        );
        let wpa2_tkip = profile_for("home", "secret", DOT11_AUTH_ALGO_RSNA_PSK, DOT11_CIPHER_ALGO_TKIP).unwrap();
        assert!(wpa2_tkip.contains("<authentication>WPA2PSK</authentication>") && wpa2_tkip.contains("<encryption>TKIP</encryption>"));
        let wpa_aes = profile_for("old", "secret", DOT11_AUTH_ALGO_WPA_PSK, DOT11_CIPHER_ALGO_CCMP).unwrap();
        assert!(wpa_aes.contains("<authentication>WPAPSK</authentication>") && wpa_aes.contains("<encryption>AES</encryption>"));
        let wpa_tkip = profile_for("old", "secret", DOT11_AUTH_ALGO_WPA_PSK, DOT11_CIPHER_ALGO_TKIP).unwrap();
        assert!(wpa_tkip.contains("<authentication>WPAPSK</authentication>") && wpa_tkip.contains("<encryption>TKIP</encryption>"));
    }
    #[test]
    fn wpa3_sae_profile() {
        let p = profile_for("modern", "secret", DOT11_AUTH_ALGO_WPA3_SAE, DOT11_CIPHER_ALGO_CCMP).unwrap();
        assert!(
            p.contains("<authentication>WPA3SAE</authentication>") && p.contains("<encryption>AES</encryption>") && p.contains("<connectionMode>auto</connectionMode>") && p.contains("<sharedKey>")
        );
    }
    #[test]
    fn names_cannot_break_the_profile() {
        let p = profile_for("a<b>&\"c", "p&<w\">", DOT11_AUTH_ALGO_RSNA_PSK, DOT11_CIPHER_ALGO_CCMP).unwrap();
        assert!(p.contains("<name>a&lt;b&gt;&amp;&quot;c</name>") && p.contains("<keyMaterial>p&amp;&lt;w&quot;&gt;</keyMaterial>"));
    }
    #[test]
    fn enterprise_and_empty_password_rejected() {
        for auth in [DOT11_AUTH_ALGO_RSNA, DOT11_AUTH_ALGO_WPA, DOT11_AUTH_ALGO_WPA3, DOT11_AUTH_ALGO_WPA3_ENT, DOT11_AUTH_ALGO_WPA3_ENT_192] {
            assert!(profile_for("corp", "secret", auth, DOT11_CIPHER_ALGO_CCMP).is_none());
        }
        for auth in [DOT11_AUTH_ALGO_RSNA_PSK, DOT11_AUTH_ALGO_WPA_PSK, DOT11_AUTH_ALGO_WPA3_SAE] {
            assert!(profile_for("home", "", auth, DOT11_CIPHER_ALGO_CCMP).is_none());
        }
    }
}
