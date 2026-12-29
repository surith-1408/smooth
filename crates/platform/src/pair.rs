//! Bluetooth devices that are not known yet: finding them and getting to know them.
use crate::net::Cmd;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use windows::core::*;
use windows::Devices::Enumeration::*;
use windows::Foundation::{Deferral, IReference, TypedEventHandler};

/// A device nearby that can be paired.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Near {
    pub id: String,
    /// Empty until it has told it.
    pub name: String,
}

const NAME: &HSTRING = h!("System.ItemNameDisplay");
/// Everything with Bluetooth, old and low energy, that is not paired.
const NEW: &HSTRING = h!("(System.Devices.Aep.ProtocolId:=\"{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}\" OR System.Devices.Aep.ProtocolId:=\"{bb7bb05e-5972-42b5-94fc-76eaa7084d49}\") AND System.Devices.Aep.IsPaired:=System.StructuredQueryType.Boolean#False");

/// A search. It ends by itself after half a minute, or with this.
pub struct Search(DeviceWatcher);
impl Search {
    pub fn start(tx: &Sender<Cmd>) -> Result<Search> {
        let props: windows_collections::IIterable<HSTRING> = vec![NAME.clone()].into();
        let w = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(NEW, &props, DeviceInformationKind::AssociationEndpoint)?;
        let send = tx.clone();
        w.Added(&TypedEventHandler::new(move |_, d: Ref<DeviceInformation>| {
            let d = d.ok()?;
            let _ = send.send(Cmd::Found(Near { id: d.Id()?.to_string(), name: d.Name().unwrap_or_default().to_string() }));
            Ok(())
        }))?;
        // Many tell their name only later.
        let send = tx.clone();
        w.Updated(&TypedEventHandler::new(move |_, d: Ref<DeviceInformationUpdate>| {
            let d = d.ok()?;
            if let Some(name) = d.Properties()?.Lookup(NAME).ok().and_then(|v| v.cast::<IReference<HSTRING>>().ok()?.Value().ok()) {
                let _ = send.send(Cmd::Found(Near { id: d.Id()?.to_string(), name: name.to_string() }));
            }
            Ok(())
        }))?;
        let send = tx.clone();
        w.EnumerationCompleted(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::SeekEnd(true));
            Ok(())
        }))?;
        w.Start()?;
        Ok(Search(w))
    }
}
impl Drop for Search {
    fn drop(&mut self) {
        let _ = self.0.Stop();
    }
}

/// Take in what was found, or its name.
pub fn add(all: &mut Vec<Near>, n: Near) {
    match all.iter_mut().find(|o| o.id == n.id) {
        Some(o) if !n.name.trim().is_empty() => o.name = n.name,
        Some(_) => {}
        None => all.push(n),
    }
}
/// What is worth showing: things with a name, each of them once, and none that is paired already.
pub fn worth(all: &[Near], paired: &[crate::net::Bluetooth]) -> Vec<Near> {
    let mut v: Vec<Near> = all.iter().filter(|n| !n.name.trim().is_empty() && !paired.iter().any(|p| p.name == n.name)).cloned().collect();
    // Many are there twice. The old kind is the one that carries sound.
    v.sort_by_key(|n| (n.name.to_lowercase(), n.id.starts_with("BluetoothLE")));
    v.dedup_by(|b, a| a.name == b.name && b.id.starts_with("BluetoothLE") && !a.id.starts_with("BluetoothLE"));
    v
}

/// What a device wants to know before it is paired, held back until somebody has answered.
#[derive(Clone, Default)]
pub struct Question(Arc<Mutex<Option<(DevicePairingRequestedEventArgs, Deferral)>>>);
impl Question {
    pub fn answer(&self, yes: bool) {
        if let Some((a, d)) = self.0.lock().unwrap().take() {
            if yes {
                let _ = a.Accept();
            }
            let _ = d.Complete();
        }
    }
}

/// Pair with it. How that went arrives as `Cmd::Paired`.
pub fn pair(tx: &Sender<Cmd>, id: String, q: &Question) {
    let (tx, q) = (tx.clone(), q.clone());
    crate::util::thread("pair", move || {
        let ok = meet(&tx, &id, &q).unwrap_or(false);
        q.answer(false);
        let _ = tx.send(Cmd::Paired(id, ok));
    });
}
fn meet(tx: &Sender<Cmd>, id: &str, q: &Question) -> Result<bool> {
    let d = DeviceInformation::CreateFromIdAsync(&HSTRING::from(id))?.join()?;
    let c = d.Pairing()?.Custom()?;
    let (tx, q, id) = (tx.clone(), q.clone(), id.to_string());
    c.PairingRequested(&TypedEventHandler::new(move |_, a: Ref<DevicePairingRequestedEventArgs>| {
        let a = a.ok()?;
        match a.PairingKind()? {
            // Whoever clicked on it has said yes already.
            DevicePairingKinds::ConfirmOnly => a.Accept(),
            DevicePairingKinds::DisplayPin => {
                let _ = tx.send(Cmd::Pin(id.clone(), a.Pin()?.to_string(), false));
                a.Accept()
            }
            // Somebody else could be answering in its place, so only a person can tell.
            DevicePairingKinds::ConfirmPinMatch => {
                *q.0.lock().unwrap() = Some((a.clone(), a.GetDeferral()?));
                let _ = tx.send(Cmd::Pin(id.clone(), a.Pin()?.to_string(), true));
                Ok(())
            }
            _ => Ok(()),
        }
    }))?;
    let kinds = DevicePairingKinds::ConfirmOnly | DevicePairingKinds::DisplayPin | DevicePairingKinds::ConfirmPinMatch;
    let s = c.PairAsync(kinds)?.join()?.Status()?;
    Ok(s == DevicePairingResultStatus::Paired || s == DevicePairingResultStatus::AlreadyPaired)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_device_once() {
        let n = |id: &str, name: &str| Near { id: id.into(), name: name.into() };
        let mut all = vec![];
        for x in [n("BluetoothLE#1", "Buds"), n("Bluetooth#2", "Buds"), n("BluetoothLE#3", ""), n("Bluetooth#4", "Mine"), n("BluetoothLE#5", " ")] {
            add(&mut all, x);
        }
        let mine = [crate::net::Bluetooth { name: "Mine".into(), ..Default::default() }];
        assert_eq!(worth(&all, &mine), [n("Bluetooth#2", "Buds")]);
        // A name that comes later, and one that is lost again.
        add(&mut all, n("BluetoothLE#3", "Watch"));
        add(&mut all, n("BluetoothLE#3", ""));
        assert_eq!(worth(&all, &mine), [n("Bluetooth#2", "Buds"), n("BluetoothLE#3", "Watch")]);
    }
}
