use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use syrup_audio_basics::midi::Ump;
use syrup_core::json::{Value, json};

use crate::exchange::{Incoming, RequestError, RequestId, Step, chunks};
use crate::message::{
    Categories, CiError, Header, Identity, Message, Packet, ProfileId, PropertyChunk, PropertyKind,
    Report, Response, Target, VERSION,
};
use crate::{Encoding, Muid, Property};

/// How long a device may take for an answer or its next part.
const PATIENCE: Duration = Duration::from_secs(3);
/// The smallest messages that every device must take.
const SMALLEST_SYSEX: u32 = 128;
const REQUEST_IDS: u8 = 128;
const MOST_PEERS: usize = 256;
const MOST_SUBSCRIBERS: usize = 1024;
const RESOURCES: &str = "ResourceList";
const DEVICE_INFO: &str = "DeviceInfo";
const MIDI_REPORTS: u8 = 1;
const PRODUCT_INSTANCE: u8 = 0;

/// Who the device is and how much it takes at once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub identity: Identity,
    /// The names that other devices show, for `DeviceInfo`.
    pub manufacturer: String,
    pub family: String,
    pub model: String,
    pub version: String,
    /// Tells two devices of the same model apart, such as the serial number: up to 16 characters.
    pub product_instance: String,
    /// The longest system exclusive message that the device takes, in bytes.
    pub max_sysex: u32,
    /// From 0 to 31, or 127 when the device has no function blocks.
    pub function_block: u8,
    /// How many property messages may arrive at the same time, from 1 to 127.
    pub requests: u8,
    /// The longest property that the device takes, in bytes.
    pub max_property: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            identity: Identity::default(),
            manufacturer: String::new(),
            family: String::new(),
            model: String::new(),
            version: String::new(),
            product_instance: String::new(),
            max_sysex: 4096,
            function_block: 0x7F,
            requests: 4,
            max_property: 1 << 20,
        }
    }
}

/// Something to send to the other devices, in this order.
#[derive(Clone, Debug, PartialEq)]
pub enum Output {
    /// A system exclusive message, with its `F0` and `F7`.
    Sysex(Vec<u8>),
    Midi(Ump),
}

/// What a device told about itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Peer {
    pub identity: Identity,
    pub categories: Categories,
    pub max_sysex: u32,
    pub version: u8,
    /// How many property messages it takes at once, once it has said so.
    pub requests: Option<u8>,
}

/// A profile that the device has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile {
    pub target: Target,
    pub id: ProfileId,
    /// The number of channels on which it is on, or `None` while it is off. It is 0 for groups and
    /// function blocks.
    pub enabled: Option<u16>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Found(Muid),
    /// The device left, or continues under another number.
    Lost(Muid),
    /// Another device had the same number, so this one has a new one. Call [`Device::discover`].
    Renumbered,
    ProductInstance(Muid, String),
    /// The answer to [`Device::ask_profiles`] for one target.
    Profiles {
        peer: Muid,
        target: Target,
        enabled: Vec<ProfileId>,
        disabled: Vec<ProfileId>,
    },
    /// A profile was turned on for some channels or off, by anyone.
    ProfileChanged {
        peer: Muid,
        profile: Profile,
    },
    ProfileAdded(Muid, Target, ProfileId),
    ProfileRemoved(Muid, Target, ProfileId),
    ProfileDetails {
        peer: Muid,
        target: Target,
        id: ProfileId,
        item: u8,
        data: Vec<u8>,
    },
    /// The answer to a question about a property. Look at [`Property::status`] too.
    Answer {
        peer: Muid,
        request: RequestId,
        result: Result<Property, RequestError>,
    },
    /// A property changed to which this device subscribed. Without a body, ask for it again.
    Update {
        peer: Muid,
        subscription: String,
        property: Property,
    },
    /// The other device ended the subscription.
    Unsubscribed {
        peer: Muid,
        subscription: String,
    },
    /// The MIDI messages between these two tell the state of the other device.
    ReportStarted(Muid, Target, Report),
    ReportEnded(Muid, Target),
    /// The device cannot do what it was asked, other than for properties.
    Refused(Muid, Response),
}

/// Decides about the profiles of the device.
pub trait ProfileDelegate: Send {
    /// Another device wants to turn a profile on for a number of channels, or off with `None`.
    /// Returns what applies from now on.
    fn set_profile(&mut self, profile: Profile, wanted: Option<u16>) -> Option<u16> {
        let _ = profile;
        wanted
    }

    /// Answers a question about a profile, whose item numbers the profile defines.
    fn details(&mut self, profile: Profile, item: u8) -> Option<Vec<u8>> {
        let _ = (profile, item);
        None
    }

    /// Receives data that only this profile defines.
    fn data(&mut self, peer: Muid, profile: Profile, data: &[u8]) {
        let _ = (peer, profile, data);
    }
}

/// Offers properties to other devices. `ResourceList` and `DeviceInfo` work without it.
pub trait PropertyDelegate: Send {
    /// The entries for `ResourceList`, such as `{"resource": "ChannelList"}`.
    fn resources(&self) -> Vec<Value>;

    fn get(&mut self, peer: Muid, request: &Property) -> Property;

    fn set(&mut self, peer: Muid, request: &Property) -> Property {
        let _ = (peer, request);
        Property::answer(405)
    }

    /// Whether the device may subscribe to changes. [`Device::publish`] sends them.
    fn may_subscribe(&mut self, peer: Muid, request: &Property) -> bool {
        let _ = (peer, request);
        false
    }
}

/// Tells other devices the current state as MIDI messages.
pub trait ReportDelegate: Send {
    /// What it can tell.
    fn supported(&self) -> Report {
        Report::ALL
    }

    /// Sends the messages that `wanted` names.
    fn report(&mut self, target: Target, wanted: Report, send: &mut dyn FnMut(Ump));
}

struct Request {
    id: RequestId,
    peer: Muid,
    kind: PropertyKind,
    /// The number on the wire, once the request is on its way.
    number: Option<u8>,
    property: Property,
    deadline: Instant,
}

struct Subscriber {
    peer: Muid,
    id: String,
    resource: String,
    resource_id: Option<String>,
}

/// Whether a request tells a subscriber about a change.
fn is_update(property: &Property) -> bool {
    matches!(
        property.text("command"),
        Some("full" | "partial" | "notify")
    )
}

/// One MIDI-CI device, which asks and answers.
pub struct Device {
    settings: Settings,
    muid: Muid,
    now: Instant,
    peers: BTreeMap<Muid, Peer>,
    profiles: Vec<Profile>,
    profile_delegate: Option<Box<dyn ProfileDelegate>>,
    property_delegate: Option<Box<dyn PropertyDelegate>>,
    report_delegate: Option<Box<dyn ReportDelegate>>,
    outputs: VecDeque<Output>,
    events: VecDeque<Event>,
    incoming: Vec<Incoming>,
    requests: Vec<Request>,
    subscribers: Vec<Subscriber>,
    subscriptions: Vec<(Muid, String)>,
    counter: u64,
}

impl std::fmt::Debug for Device {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Device")
            .field("muid", &self.muid)
            .field("peers", &self.peers)
            .field("profiles", &self.profiles)
            .finish_non_exhaustive()
    }
}

impl Device {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            muid: Muid::random(),
            now: Instant::now(),
            peers: BTreeMap::new(),
            profiles: Vec::new(),
            profile_delegate: None,
            property_delegate: None,
            report_delegate: None,
            outputs: VecDeque::new(),
            events: VecDeque::new(),
            incoming: Vec::new(),
            requests: Vec::new(),
            subscribers: Vec::new(),
            subscriptions: Vec::new(),
            counter: 0,
        }
    }

    pub fn with_profiles(mut self, delegate: impl ProfileDelegate + 'static) -> Self {
        self.profile_delegate = Some(Box::new(delegate));
        self
    }

    pub fn with_properties(mut self, delegate: impl PropertyDelegate + 'static) -> Self {
        self.property_delegate = Some(Box::new(delegate));
        self
    }

    pub fn with_reports(mut self, delegate: impl ReportDelegate + 'static) -> Self {
        self.report_delegate = Some(Box::new(delegate));
        self
    }

    pub fn muid(&self) -> Muid {
        self.muid
    }

    pub fn peers(&self) -> impl Iterator<Item = (Muid, &Peer)> {
        self.peers.iter().map(|(muid, peer)| (*muid, peer))
    }

    pub fn peer(&self, muid: Muid) -> Option<&Peer> {
        self.peers.get(&muid)
    }

    pub fn profiles(&self) -> &[Profile] {
        &self.profiles
    }

    pub fn next_output(&mut self) -> Option<Output> {
        self.outputs.pop_front()
    }

    pub fn next_event(&mut self) -> Option<Event> {
        self.events.pop_front()
    }

    /// What this device can do. Every device can ask, so only answers count.
    fn categories(&self) -> Categories {
        let mut categories = Categories::PROPERTIES;
        if self.profile_delegate.is_some() {
            categories = categories | Categories::PROFILES;
        }
        if self.report_delegate.is_some() {
            categories = categories | Categories::PROCESS_INQUIRY;
        }
        categories
    }

    fn send(&mut self, target: Target, destination: Muid, message: Message) {
        let peer = self.peers.get(&destination);
        let version = peer.map_or(VERSION, |peer| peer.version.min(VERSION));
        self.send_as(version, target, destination, message);
    }

    fn send_as(&mut self, version: u8, target: Target, destination: Muid, message: Message) {
        let packet = Packet {
            target,
            version,
            source: self.muid,
            destination,
            message,
        };
        self.outputs.push_back(Output::Sysex(packet.to_bytes()));
    }

    fn refuse(&mut self, header: &Header, status: u8) {
        if header.destination != Muid::BROADCAST {
            let response = Response::new(header.number, status);
            self.send_as(
                header.version.min(VERSION),
                header.target,
                header.source,
                Message::Nak(response),
            );
        }
    }

    /// Asks every device to introduce itself.
    pub fn discover(&mut self) {
        let message = Message::Discovery {
            identity: self.settings.identity,
            categories: self.categories(),
            max_sysex: self.settings.max_sysex,
            output_path: 0,
        };
        self.send(Target::FunctionBlock, Muid::BROADCAST, message);
    }

    /// Tells every device that this one leaves. Call it before the connection closes.
    pub fn leave(&mut self) {
        self.invalidate(self.muid);
    }

    fn invalidate(&mut self, muid: Muid) {
        let message = Message::Invalidate(muid);
        self.send(Target::FunctionBlock, Muid::BROADCAST, message);
    }

    fn renumber(&mut self) {
        self.invalidate(self.muid);
        let old = self.muid;
        while self.muid == old || self.peers.contains_key(&self.muid) {
            self.muid = Muid::random();
        }
        let peers: Vec<_> = self.peers.keys().copied().collect();
        for peer in peers {
            self.forget(peer);
        }
        self.events.push_back(Event::Renumbered);
    }

    /// Asks for the product instance, which stays the same when the device restarts.
    pub fn ask_product_instance(&mut self, peer: Muid) {
        let message = Message::Endpoint(PRODUCT_INSTANCE);
        self.send(Target::FunctionBlock, peer, message);
    }

    /// Asks for the profiles of one part or, with [`Target::FunctionBlock`], of all parts.
    pub fn ask_profiles(&mut self, peer: Muid, target: Target) {
        self.send(target, peer, Message::Profiles);
    }

    /// Asks a device to turn a profile on for a number of channels, or off with `None`.
    pub fn ask_profile(&mut self, peer: Muid, target: Target, id: ProfileId, on: Option<u16>) {
        let message = on.map_or(Message::ProfileOff(id), |channels| {
            Message::ProfileOn(id, channels)
        });
        self.send(target, peer, message);
    }

    pub fn ask_profile_details(&mut self, peer: Muid, target: Target, id: ProfileId, item: u8) {
        self.send(target, peer, Message::ProfileDetails(id, item));
    }

    /// Sends data that only this profile defines.
    pub fn send_profile_data(&mut self, peer: Muid, target: Target, id: ProfileId, data: Vec<u8>) {
        self.send(target, peer, Message::ProfileData(id, data));
    }

    /// Adds a profile to this device and tells the others.
    pub fn add_profile(&mut self, profile: Profile) {
        self.profiles
            .retain(|old| (old.target, old.id) != (profile.target, profile.id));
        self.profiles.push(profile);
        self.profiles.sort_by_key(|profile| profile.target);
        let message = Message::ProfileAdded(profile.id);
        self.send(profile.target, Muid::BROADCAST, message);
        if profile.enabled.is_some() {
            self.tell_profile(profile, profile.enabled);
        }
    }

    pub fn remove_profile(&mut self, target: Target, id: ProfileId) {
        let count = self.profiles.len();
        self.profiles
            .retain(|profile| (profile.target, profile.id) != (target, id));
        if self.profiles.len() < count {
            self.send(target, Muid::BROADCAST, Message::ProfileRemoved(id));
        }
    }

    /// Turns a profile of this device on or off and tells the others.
    pub fn set_profile(&mut self, target: Target, id: ProfileId, enabled: Option<u16>) {
        let mut profiles = self.profiles.iter_mut();
        let found = profiles.find(|profile| (profile.target, profile.id) == (target, id));
        if let Some(profile) = found {
            let before = std::mem::replace(&mut profile.enabled, enabled);
            let profile = *profile;
            self.tell_profile(profile, enabled.or(before));
        }
    }

    fn tell_profile(&mut self, profile: Profile, channels: Option<u16>) {
        let channels = channels.unwrap_or_default();
        let message = if profile.enabled.is_some() {
            Message::ProfileEnabled(profile.id, channels)
        } else {
            Message::ProfileDisabled(profile.id, channels)
        };
        self.send(profile.target, Muid::BROADCAST, message);
    }

    /// Asks for the current state as MIDI messages.
    pub fn ask_report(&mut self, peer: Muid, target: Target, report: Report) {
        self.send(target, peer, Message::Report(report));
    }

    /// Asks for a property. An [`Event::Answer`] follows.
    pub fn get(&mut self, peer: Muid, property: Property) -> RequestId {
        self.request(peer, PropertyKind::Get, property)
    }

    /// Changes a property. An [`Event::Answer`] follows.
    pub fn set(&mut self, peer: Muid, property: Property) -> RequestId {
        self.request(peer, PropertyKind::Set, property)
    }

    /// Asks to hear of changes. The answer has the text `subscribeId`, and an [`Event::Update`]
    /// follows for each change.
    pub fn subscribe(&mut self, peer: Muid, property: Property) -> RequestId {
        let property = property.with("command", "start");
        self.request(peer, PropertyKind::Subscribe, property)
    }

    pub fn unsubscribe(&mut self, peer: Muid, subscription: &str) -> RequestId {
        self.subscriptions
            .retain(|(owner, id)| (*owner, id.as_str()) != (peer, subscription));
        let property = Property::default()
            .with("command", "end")
            .with("subscribeId", subscription);
        self.request(peer, PropertyKind::Subscribe, property)
    }

    /// Tells the subscribers that a property of this device changed. A newer value replaces one that
    /// still waits. `resource_id` is its `resId`.
    /// With a body they learn the new value, and without one they ask for it.
    pub fn publish(&mut self, resource: &str, resource_id: Option<&str>, body: Option<&Value>) {
        let command = if body.is_some() { "full" } else { "notify" };
        let subscribers = self.subscribers.iter();
        let updates: Vec<_> = subscribers
            .filter(|it| it.resource == resource && it.resource_id.as_deref() == resource_id)
            .map(|it| (it.peer, it.id.clone()))
            .collect();
        for (peer, id) in updates {
            self.requests.retain(|it| {
                let is_same = it.peer == peer && it.property.text("subscribeId") == Some(&id);
                it.number.is_some() || !is_same || !is_update(&it.property)
            });
            let mut property = Property::default()
                .with("command", command)
                .with("subscribeId", id);
            if let Some(body) = body {
                property = property.with_json(body);
            }
            self.request(peer, PropertyKind::Subscribe, property);
        }
    }

    fn request(&mut self, peer: Muid, kind: PropertyKind, property: Property) -> RequestId {
        self.counter += 1;
        let id = RequestId(self.counter);
        let Some(known) = self.peers.get(&peer) else {
            self.answer(peer, id, Err(RequestError::Lost));
            return id;
        };
        let is_new = !self.requests.iter().any(|request| request.peer == peer);
        let must_ask = known.requests.is_none() && is_new;
        self.requests.push(Request {
            id,
            peer,
            kind,
            number: None,
            property,
            deadline: self.now + PATIENCE,
        });
        if must_ask {
            let message = Message::Properties {
                requests: self.settings.requests,
                version: (0, 0),
            };
            self.send(Target::FunctionBlock, peer, message);
        } else {
            self.send_waiting(peer);
        }
        id
    }

    /// Sends the requests for which the other device has room.
    fn send_waiting(&mut self, peer: Muid) {
        let Some(known) = self.peers.get(&peer).copied() else {
            return;
        };
        let Some(room) = known.requests else {
            return;
        };
        loop {
            let of_peer = self.requests.iter().filter(|request| request.peer == peer);
            let used: Vec<u8> = of_peer.filter_map(|request| request.number).collect();
            if used.len() >= usize::from(room.max(1)) {
                return;
            }
            let free = (0..REQUEST_IDS).find(|number| !used.contains(number));
            let mut requests = self.requests.iter_mut();
            let next = requests.find(|it| it.peer == peer && it.number.is_none());
            let (Some(number), Some(request)) = (free, next) else {
                return;
            };
            request.number = Some(number);
            request.deadline = self.now + PATIENCE;
            let kind = request.kind;
            let parts = chunks(number, &request.property, known.max_sysex);
            self.send_property(peer, kind, parts);
        }
    }

    fn send_property(&mut self, peer: Muid, kind: PropertyKind, parts: Vec<PropertyChunk>) {
        for part in parts {
            self.send(Target::FunctionBlock, peer, Message::Property(kind, part));
        }
    }

    fn answer(&mut self, peer: Muid, request: RequestId, result: Result<Property, RequestError>) {
        self.events.push_back(Event::Answer {
            peer,
            request,
            result,
        });
    }

    /// Ends the request with this number and reports how it went.
    fn finish(&mut self, peer: Muid, number: u8, result: Result<Property, RequestError>) {
        let mut requests = self.requests.iter();
        let found = requests.position(|it| it.peer == peer && it.number == Some(number));
        let Some(index) = found else {
            return;
        };
        let request = self.requests.remove(index);
        self.end(&request, result);
        self.send_waiting(peer);
    }

    fn end(&mut self, request: &Request, result: Result<Property, RequestError>) {
        let command = request.property.text("command");
        if let (Some("start"), Ok(answer)) = (command, &result) {
            if let (true, Some(id)) = (answer.is_success(), answer.text("subscribeId")) {
                self.subscriptions.push((request.peer, id.to_owned()));
            }
        }
        if !is_update(&request.property) {
            self.answer(request.peer, request.id, result);
        } else if result.is_ok_and(|answer| answer.status() == Some(404)) {
            let id = request.property.text("subscribeId");
            self.subscribers
                .retain(|it| (it.peer, Some(it.id.as_str())) != (request.peer, id));
        }
    }

    fn forget(&mut self, peer: Muid) {
        if self.peers.remove(&peer).is_none() {
            return;
        }
        self.incoming.retain(|incoming| incoming.peer != peer);
        self.subscribers
            .retain(|subscriber| subscriber.peer != peer);
        self.subscriptions.retain(|(owner, _)| *owner != peer);
        let (lost, kept) = std::mem::take(&mut self.requests)
            .into_iter()
            .partition(|request: &Request| request.peer == peer);
        self.requests = kept;
        for request in lost {
            self.end(&request, Err(RequestError::Lost));
        }
        self.events.push_back(Event::Lost(peer));
    }

    /// Gives up on devices that do not answer. Call this a few times a second.
    pub fn tick(&mut self, now: Instant) {
        self.now = now;
        let (late, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.incoming)
            .into_iter()
            .partition(|incoming| incoming.deadline <= now);
        self.incoming = kept;
        for incoming in late {
            if incoming.kind.reply().is_some() {
                let mut response = Response::new(incoming.kind.number(), Response::TIMED_OUT);
                response.details[0] = incoming.request;
                self.send(Target::FunctionBlock, incoming.peer, Message::Nak(response));
            }
        }
        let (late, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.requests)
            .into_iter()
            .partition(|request| request.deadline <= now && self.is_due(request));
        self.requests = kept;
        for request in late {
            if let (Some(number), Some(_)) = (request.number, self.peers.get(&request.peer)) {
                let mut response = Response::new(request.kind.number(), Response::TERMINATED);
                response.details[0] = number;
                self.send(Target::FunctionBlock, request.peer, Message::Nak(response));
            }
            self.end(&request, Err(RequestError::TimedOut));
            self.send_waiting(request.peer);
        }
    }

    /// Requests that wait for others only become late when nothing else moves.
    fn is_due(&self, request: &Request) -> bool {
        let known = self.peers.get(&request.peer);
        request.number.is_some() || known.is_none_or(|peer| peer.requests.is_none())
    }

    /// Takes a system exclusive message, with or without its `F0` and `F7`. Other messages and
    /// those for other devices have no effect.
    pub fn receive(&mut self, bytes: &[u8], now: Instant) {
        self.now = now;
        let Ok((header, rest)) = Header::read(bytes) else {
            return;
        };
        if header.source == self.muid {
            self.renumber();
            return;
        }
        if header.source == Muid::BROADCAST
            || header.destination != self.muid && header.destination != Muid::BROADCAST
        {
            return;
        }
        match Message::read(&header, rest) {
            Ok(message) => self.handle(&header, message),
            Err(error) => {
                let status = match error {
                    CiError::Unknown(_) => Response::NOT_SUPPORTED,
                    _ => Response::MALFORMED,
                };
                if !matches!(header.number, 0x7D..=0x7F) {
                    self.refuse(&header, status);
                }
            }
        }
    }

    fn meet(&mut self, header: &Header, identity: Identity, categories: Categories, sysex: u32) {
        let peer = Peer {
            identity,
            categories,
            max_sysex: sysex.max(SMALLEST_SYSEX),
            version: header.version,
            requests: None,
        };
        if let Some(known) = self.peers.get_mut(&header.source) {
            let requests = known.requests;
            *known = Peer { requests, ..peer };
        } else if self.peers.len() < MOST_PEERS {
            self.peers.insert(header.source, peer);
            self.events.push_back(Event::Found(header.source));
        }
    }

    fn handle(&mut self, header: &Header, message: Message) {
        let peer = header.source;
        let target = header.target;
        match message {
            Message::Discovery {
                identity,
                categories,
                max_sysex,
                output_path,
            } => {
                self.meet(header, identity, categories, max_sysex);
                let reply = Message::DiscoveryReply {
                    identity: self.settings.identity,
                    categories: self.categories(),
                    max_sysex: self.settings.max_sysex,
                    output_path,
                    function_block: self.settings.function_block,
                };
                let version = header.version.min(VERSION);
                self.send_as(version, Target::FunctionBlock, peer, reply);
                return;
            }
            Message::DiscoveryReply {
                identity,
                categories,
                max_sysex,
                ..
            } => {
                self.meet(header, identity, categories, max_sysex);
                return;
            }
            Message::Invalidate(muid) if muid == self.muid => {
                self.renumber();
                return;
            }
            Message::Invalidate(muid) => {
                self.forget(muid);
                return;
            }
            _ => {}
        }
        if !self.peers.contains_key(&peer) {
            return;
        }
        match message {
            Message::Endpoint(PRODUCT_INSTANCE) if !self.settings.product_instance.is_empty() => {
                let text = self.settings.product_instance.chars();
                let text = text.filter(|character| matches!(character, ' '..='~'));
                let bytes = text.take(16).map(|character| character as u8).collect();
                self.send(target, peer, Message::EndpointReply(0, bytes));
            }
            Message::Endpoint(_) => self.refuse(header, Response::NOT_SUPPORTED),
            Message::EndpointReply(status, data) => {
                if status == PRODUCT_INSTANCE {
                    let text = String::from_utf8_lossy(&data).into_owned();
                    self.events.push_back(Event::ProductInstance(peer, text));
                }
            }
            Message::Ack(response) => self.wait(peer, &response),
            Message::Nak(response) => self.refused(peer, response),
            Message::Properties { requests, .. } => {
                self.learn_requests(peer, requests);
                let reply = Message::PropertiesReply {
                    requests: self.settings.requests,
                    version: (0, 0),
                };
                self.send(Target::FunctionBlock, peer, reply);
            }
            Message::PropertiesReply { requests, .. } => self.learn_requests(peer, requests),
            Message::Property(kind, chunk) => self.property(header, kind, &chunk),
            Message::Process | Message::Report(_) => self.process(header, &message),
            Message::ProcessReply(_) => {}
            Message::ReportReply(report) => {
                let event = Event::ReportStarted(peer, target, report);
                self.events.push_back(event);
            }
            Message::ReportEnd => self.events.push_back(Event::ReportEnded(peer, target)),
            other => self.profile(header, other),
        }
    }

    fn learn_requests(&mut self, peer: Muid, requests: u8) {
        if let Some(known) = self.peers.get_mut(&peer) {
            known.requests = Some(requests);
        }
        self.send_waiting(peer);
    }

    /// The other device needs more time.
    fn wait(&mut self, peer: Muid, response: &Response) {
        if response.status == Response::WAIT {
            let more = Duration::from_millis(100) * u32::from(response.data);
            let now = self.now;
            let mut requests = self.requests.iter_mut();
            let number = Some(response.details[0]);
            if let Some(it) = requests.find(|it| it.peer == peer && it.number == number) {
                it.deadline = now + more.max(PATIENCE);
            }
        }
    }

    fn refused(&mut self, peer: Muid, response: Response) {
        let number = response.details[0];
        let kind = [
            PropertyKind::Get,
            PropertyKind::Set,
            PropertyKind::Subscribe,
        ]
        .into_iter()
        .find(|kind| kind.number() == response.original);
        if let Some(kind) = kind {
            self.incoming
                .retain(|it| (it.peer, it.kind, it.request) != (peer, kind, number));
            self.finish(peer, number, Err(RequestError::Refused(response)));
        } else if response.original == 0x30 {
            let (refused, kept) = std::mem::take(&mut self.requests)
                .into_iter()
                .partition(|request: &Request| request.peer == peer && request.number.is_none());
            self.requests = kept;
            for request in refused {
                self.end(&request, Err(RequestError::Refused(response.clone())));
            }
        } else {
            self.events.push_back(Event::Refused(peer, response));
        }
    }

    fn profile(&mut self, header: &Header, message: Message) {
        let peer = header.source;
        let target = header.target;
        let mut profiles = self.profiles.iter();
        let mut own = |id| profiles.position(|it| (it.target, it.id) == (target, id));
        match message {
            Message::Profiles => self.list_profiles(header),
            Message::ProfileOn(id, _) | Message::ProfileOff(id) => {
                let wanted = match message {
                    Message::ProfileOn(_, channels) => Some(channels),
                    _ => None,
                };
                let (Some(index), Some(delegate)) = (own(id), &mut self.profile_delegate) else {
                    self.refuse(header, Response::PROFILE_NOT_SUPPORTED);
                    return;
                };
                let enabled = delegate.set_profile(self.profiles[index], wanted);
                self.set_profile(target, id, enabled);
            }
            Message::ProfileDetails(id, item) => {
                let index = own(id);
                let delegate = self.profile_delegate.as_mut();
                let details = index
                    .zip(delegate)
                    .and_then(|(index, delegate)| delegate.details(self.profiles[index], item));
                match details {
                    Some(data) => {
                        let reply = Message::ProfileDetailsReply(id, item, data);
                        self.send(target, peer, reply);
                    }
                    None => self.refuse(header, Response::PROFILE_NOT_SUPPORTED),
                }
            }
            Message::ProfileData(id, data) => {
                if let (Some(index), Some(delegate)) = (own(id), &mut self.profile_delegate) {
                    delegate.data(peer, self.profiles[index], &data);
                }
            }
            Message::ProfilesReply { enabled, disabled } => {
                self.events.push_back(Event::Profiles {
                    peer,
                    target,
                    enabled,
                    disabled,
                });
            }
            Message::ProfileEnabled(id, _) | Message::ProfileDisabled(id, _) => {
                let enabled = match message {
                    Message::ProfileEnabled(_, channels) => Some(channels),
                    _ => None,
                };
                let profile = Profile {
                    target,
                    id,
                    enabled,
                };
                self.events
                    .push_back(Event::ProfileChanged { peer, profile });
            }
            Message::ProfileAdded(id) => {
                self.events.push_back(Event::ProfileAdded(peer, target, id));
            }
            Message::ProfileRemoved(id) => {
                let event = Event::ProfileRemoved(peer, target, id);
                self.events.push_back(event);
            }
            Message::ProfileDetailsReply(id, item, data) => {
                self.events.push_back(Event::ProfileDetails {
                    peer,
                    target,
                    id,
                    item,
                    data,
                });
            }
            _ => {}
        }
    }

    /// Answers for one target, or for every target with profiles and the function block last.
    fn list_profiles(&mut self, header: &Header) {
        if self.profile_delegate.is_none() {
            self.refuse(header, Response::NOT_SUPPORTED);
            return;
        }
        let mut targets = vec![header.target];
        if header.target == Target::FunctionBlock {
            let all = self.profiles.iter().map(|profile| profile.target);
            targets.extend(all);
            targets.sort_unstable();
            targets.dedup();
        }
        for target in targets {
            let of_target = self.profiles.iter().filter(|it| it.target == target);
            let (on, off): (Vec<_>, Vec<_>) = of_target.partition(|it| it.enabled.is_some());
            let ids = |profiles: Vec<&Profile>| profiles.iter().map(|it| it.id).collect();
            let reply = Message::ProfilesReply {
                enabled: ids(on),
                disabled: ids(off),
            };
            self.send(target, header.source, reply);
        }
    }

    fn process(&mut self, header: &Header, message: &Message) {
        let Some(delegate) = &mut self.report_delegate else {
            self.refuse(header, Response::NOT_SUPPORTED);
            return;
        };
        let (peer, target) = (header.source, header.target);
        let Message::Report(wanted) = message else {
            self.send(target, peer, Message::ProcessReply(MIDI_REPORTS));
            return;
        };
        let report = wanted.both(delegate.supported());
        let mut packets = VecDeque::new();
        if report.amount != 0 {
            delegate.report(target, report, &mut |packet| {
                packets.push_back(Output::Midi(packet));
            });
        }
        self.send(target, peer, Message::ReportReply(report));
        self.outputs.append(&mut packets);
        self.send(target, peer, Message::ReportEnd);
    }

    fn property(&mut self, header: &Header, kind: PropertyKind, chunk: &PropertyChunk) {
        let peer = header.source;
        let deadline = self.now + PATIENCE;
        if kind == PropertyKind::Notify {
            self.notified(peer, chunk);
            return;
        }
        let mut requests = self.requests.iter_mut();
        let asked = requests.find(|request| {
            let is_answer = request.kind.reply() == Some(kind);
            request.peer == peer && is_answer && request.number == Some(chunk.request)
        });
        let is_answer = kind.reply().is_none();
        let usual = match asked {
            Some(request) => {
                request.deadline = deadline;
                match kind {
                    PropertyKind::GetReply => request.property.encoding().unwrap_or_default(),
                    _ => Encoding::Ascii,
                }
            }
            None if is_answer => return,
            None => Encoding::Ascii,
        };
        let key = (peer, kind, chunk.request);
        let mut incoming = self.incoming.iter();
        let known = incoming.position(|it| (it.peer, it.kind, it.request) == key);
        let index = match known {
            Some(index) if chunk.number != 1 => index,
            _ => {
                if let Some(index) = known {
                    self.incoming.swap_remove(index);
                }
                if chunk.number != 1 {
                    self.fail(header, chunk, Step::OutOfOrder);
                    return;
                }
                let of_peer = self.incoming.iter().filter(|it| it.peer == peer);
                if !is_answer && of_peer.count() >= usize::from(self.settings.requests.max(1)) {
                    self.reply(peer, kind, chunk.request, &Property::answer(343));
                    return;
                }
                let Some(incoming) = Incoming::new(peer, kind, chunk, deadline) else {
                    self.fail(header, chunk, Step::BadHeader);
                    return;
                };
                self.incoming.push(incoming);
                self.incoming.len() - 1
            }
        };
        let incoming = &mut self.incoming[index];
        incoming.deadline = deadline;
        let step = incoming.add(chunk, usual, self.settings.max_property);
        if matches!(step, Step::More) {
            return;
        }
        self.incoming.swap_remove(index);
        match step {
            Step::Finished(property) if is_answer => {
                self.finish(peer, chunk.request, Ok(property));
            }
            Step::Finished(property) => {
                let answer = match kind {
                    PropertyKind::Get => self.read_property(peer, &property),
                    PropertyKind::Set => self.write_property(peer, &property),
                    _ => self.subscription(peer, &property),
                };
                self.reply(peer, kind, chunk.request, &answer);
            }
            step => self.fail(header, chunk, step),
        }
    }

    fn reply(&mut self, peer: Muid, kind: PropertyKind, number: u8, answer: &Property) {
        let max_sysex = self.peers.get(&peer).map(|peer| peer.max_sysex);
        if let (Some(kind), Some(max_sysex)) = (kind.reply(), max_sysex) {
            self.send_property(peer, kind, chunks(number, answer, max_sysex));
        }
    }

    /// Tells both sides that a message cannot be read.
    fn fail(&mut self, header: &Header, chunk: &PropertyChunk, step: Step) {
        let kinds = [
            PropertyKind::Get,
            PropertyKind::Set,
            PropertyKind::Subscribe,
        ];
        let kind = kinds
            .into_iter()
            .find(|kind| kind.number() == header.number);
        let status = match step {
            Step::OutOfOrder => None,
            Step::TooLarge => Some(413),
            Step::BadEncoding => Some(415),
            _ => Some(400),
        };
        if let (Some(kind), Some(status)) = (kind, status) {
            let answer = Property::answer(status);
            self.reply(header.source, kind, chunk.request, &answer);
            return;
        }
        let status = status.map_or(Response::CHUNKS_OUT_OF_ORDER, |_| Response::TERMINATED);
        let mut response = Response::new(header.number, status);
        let [low, high] = [chunk.number & 0x7F, chunk.number >> 7].map(|half| half as u8);
        response.details = [chunk.request, low, high, 0, 0];
        self.send(header.target, header.source, Message::Nak(response));
        if kind.is_none() {
            let error = Err(RequestError::Unreadable);
            self.finish(header.source, chunk.request, error);
        }
    }

    /// Older devices ask for more time or cancel with a message of its own kind.
    fn notified(&mut self, peer: Muid, chunk: &PropertyChunk) {
        const WAIT: u16 = 100;
        const TERMINATE: u16 = 144;
        let header = Property::read_header(&chunk.header).unwrap_or_default();
        let number = Some(chunk.request);
        match header.status() {
            Some(WAIT) => {
                let deadline = self.now + PATIENCE;
                let mut requests = self.requests.iter_mut();
                if let Some(it) = requests.find(|it| it.peer == peer && it.number == number) {
                    it.deadline = deadline;
                }
            }
            Some(TERMINATE) => {
                self.incoming
                    .retain(|it| (it.peer, it.request) != (peer, chunk.request));
                let response = Response::new(0x3F, Response::TERMINATED);
                let result = Err(RequestError::Refused(response));
                self.finish(peer, chunk.request, result);
            }
            _ => {}
        }
    }

    fn read_property(&mut self, peer: Muid, request: &Property) -> Property {
        let mut answer = match request.resource() {
            RESOURCES => {
                let mut list = vec![json!({"resource": DEVICE_INFO})];
                if let Some(delegate) = &self.property_delegate {
                    list.extend(delegate.resources());
                }
                Property::answer(200).with_json(&Value::Array(list))
            }
            DEVICE_INFO => {
                let settings = &self.settings;
                let identity = settings.identity;
                Property::answer(200).with_json(&json!({
                    "manufacturerId": identity.manufacturer,
                    "familyId": identity.family,
                    "modelId": identity.model,
                    "versionId": identity.version,
                    "manufacturer": settings.manufacturer,
                    "family": settings.family,
                    "model": settings.model,
                    "version": settings.version,
                }))
            }
            _ => match &mut self.property_delegate {
                Some(delegate) => delegate.get(peer, request),
                None => Property::answer(404),
            },
        };
        if let (true, Some(encoding)) = (request.has_encoding(), request.encoding()) {
            if !answer.has_encoding() {
                answer = answer.encoded(encoding);
            }
        }
        answer
    }

    fn write_property(&mut self, peer: Muid, request: &Property) -> Property {
        match (request.resource(), &mut self.property_delegate) {
            (RESOURCES | DEVICE_INFO, _) => Property::answer(405),
            (_, Some(delegate)) => delegate.set(peer, request),
            (_, None) => Property::answer(404),
        }
    }

    fn subscription(&mut self, peer: Muid, request: &Property) -> Property {
        let id = request.text("subscribeId").unwrap_or_default().to_owned();
        let owned = (peer, id);
        match request.text("command") {
            Some("start") => {
                let delegate = self.property_delegate.as_mut();
                let is_allowed = delegate.is_some_and(|it| it.may_subscribe(peer, request));
                if !is_allowed {
                    return Property::answer(405);
                }
                if self.subscribers.len() >= MOST_SUBSCRIBERS {
                    return Property::answer(343);
                }
                self.counter += 1;
                let id = format!("s{}", self.counter);
                self.subscribers.push(Subscriber {
                    peer,
                    id: id.clone(),
                    resource: request.resource().to_owned(),
                    resource_id: request.text("resId").map(str::to_owned),
                });
                Property::answer(200).with("subscribeId", id)
            }
            Some("end") => {
                let count = self.subscribers.len();
                self.subscribers
                    .retain(|it| (it.peer, &it.id) != (owned.0, &owned.1));
                if self.subscribers.len() < count {
                    return Property::answer(200);
                }
                let mut subscriptions = self.subscriptions.iter();
                let Some(index) = subscriptions.position(|it| *it == owned) else {
                    return Property::answer(404);
                };
                let (peer, subscription) = self.subscriptions.swap_remove(index);
                self.events
                    .push_back(Event::Unsubscribed { peer, subscription });
                Property::answer(200)
            }
            Some("full" | "partial" | "notify") if self.subscriptions.contains(&owned) => {
                self.events.push_back(Event::Update {
                    peer,
                    subscription: owned.1,
                    property: request.clone(),
                });
                Property::answer(200)
            }
            Some("full" | "partial" | "notify") => Property::answer(404),
            _ => Property::answer(400),
        }
    }
}
