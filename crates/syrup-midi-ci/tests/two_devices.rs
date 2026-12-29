use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use syrup_audio_basics::midi::Ump;
use syrup_core::json::{Value, json};
use syrup_midi_ci::{
    Categories, Device, Encoding, Event, Message, Muid, Output, Packet, Profile, ProfileDelegate,
    ProfileId, Property, PropertyChunk, PropertyDelegate, PropertyKind, Report, ReportDelegate,
    RequestError, Response, Settings, Target,
};

const DRAWBARS: ProfileId = ProfileId::standard(0, 0x21, 1, 1);

struct Synth(Arc<Mutex<Value>>);

impl PropertyDelegate for Synth {
    fn resources(&self) -> Vec<Value> {
        vec![json!({"resource": "X-Patch", "canSubscribe": true})]
    }

    fn get(&mut self, _peer: Muid, request: &Property) -> Property {
        match request.resource() {
            "X-Patch" => Property::answer(200).with_json(&self.0.lock().unwrap()),
            _ => Property::answer(404),
        }
    }

    fn set(&mut self, _peer: Muid, request: &Property) -> Property {
        match request.json() {
            Ok(value) => {
                *self.0.lock().unwrap() = value;
                Property::answer(200)
            }
            Err(_) => Property::answer(400),
        }
    }

    fn may_subscribe(&mut self, _peer: Muid, request: &Property) -> bool {
        request.resource() == "X-Patch"
    }
}

struct AtMostFour;

impl ProfileDelegate for AtMostFour {
    fn set_profile(&mut self, _profile: Profile, wanted: Option<u16>) -> Option<u16> {
        wanted.map(|channels| channels.min(4))
    }

    fn details(&mut self, _profile: Profile, item: u8) -> Option<Vec<u8>> {
        (item == 1).then(|| vec![1, 2, 3])
    }
}

struct Notes;

impl ReportDelegate for Notes {
    fn supported(&self) -> Report {
        Report {
            system: 0,
            ..Report::ALL
        }
    }

    fn report(&mut self, _target: Target, _wanted: Report, send: &mut dyn FnMut(Ump)) {
        send(Ump::note_on(0, 0, 60, 0x8000));
        send(Ump::control_change(0, 0, 7, u32::MAX));
    }
}

struct Pair {
    host: Device,
    synth: Device,
    patch: Arc<Mutex<Value>>,
    now: Instant,
    longest: usize,
    midi: Vec<Ump>,
}

impl Pair {
    fn new(synth: Settings) -> Self {
        let patch = Arc::new(Mutex::new(json!({"name": "Größe 🎹"})));
        let synth = Device::new(synth)
            .with_properties(Synth(patch.clone()))
            .with_profiles(AtMostFour)
            .with_reports(Notes);
        let mut pair = Self {
            host: Device::new(Settings::default()),
            synth,
            patch,
            now: Instant::now(),
            longest: 0,
            midi: Vec::new(),
        };
        pair.host.discover();
        pair.run();
        assert_eq!(
            pair.host.next_event(),
            Some(Event::Found(pair.synth.muid()))
        );
        assert_eq!(
            pair.synth.next_event(),
            Some(Event::Found(pair.host.muid()))
        );
        pair
    }

    fn run(&mut self) {
        loop {
            let mut is_quiet = true;
            while let Some(output) = self.host.next_output() {
                is_quiet = false;
                if let Output::Sysex(bytes) = output {
                    self.longest = self.longest.max(bytes.len());
                    self.synth.receive(&bytes, self.now);
                }
            }
            while let Some(output) = self.synth.next_output() {
                is_quiet = false;
                match output {
                    Output::Sysex(bytes) => self.host.receive(&bytes, self.now),
                    Output::Midi(packet) => self.midi.push(packet),
                }
            }
            if is_quiet {
                return;
            }
        }
    }

    fn answer(&mut self) -> Result<Property, RequestError> {
        self.run();
        match self.host.next_event() {
            Some(Event::Answer { result, .. }) => result,
            other => panic!("no answer: {other:?}"),
        }
    }
}

#[test]
fn devices_know_each_other() {
    let mut pair = Pair::new(Settings {
        product_instance: "serial 7".to_owned(),
        ..Settings::default()
    });
    let peer = pair.synth.muid();
    let categories = pair.host.peer(peer).unwrap().categories;
    assert!(categories.contains(Categories::PROFILES | Categories::PROCESS_INQUIRY));
    pair.host.ask_product_instance(peer);
    pair.run();
    let event = Event::ProductInstance(peer, "serial 7".to_owned());
    assert_eq!(pair.host.next_event(), Some(event));
    pair.synth.leave();
    pair.run();
    assert_eq!(pair.host.next_event(), Some(Event::Lost(peer)));
    assert_eq!(pair.host.peers().count(), 0);
}

#[test]
fn properties_travel_both_ways() {
    let mut pair = Pair::new(Settings::default());
    let peer = pair.synth.muid();
    pair.host.get(peer, Property::of("ResourceList"));
    let list = pair.answer().unwrap().json().unwrap();
    assert_eq!(list[0]["resource"], "DeviceInfo");
    assert_eq!(list[1]["resource"], "X-Patch");
    for encoding in [Encoding::Ascii, Encoding::Mcoded7, Encoding::Zlib] {
        let long: Vec<u32> = (0..5000).collect();
        let value = json!({"name": "é", "values": long});
        let change = Property::of("X-Patch").with_json(&value).encoded(encoding);
        pair.host.set(peer, change);
        assert!(pair.answer().unwrap().is_success());
        assert_eq!(*pair.patch.lock().unwrap(), value);
        pair.host
            .get(peer, Property::of("X-Patch").encoded(encoding));
        assert_eq!(pair.answer().unwrap().json().unwrap(), value);
    }
    assert!(pair.longest <= 4096, "{}", pair.longest);
    pair.host.get(peer, Property::of("Nothing"));
    assert_eq!(pair.answer().unwrap().status(), Some(404));
}

#[test]
fn more_requests_than_fit_wait_for_room() {
    let mut pair = Pair::new(Settings {
        requests: 1,
        max_sysex: 128,
        ..Settings::default()
    });
    let peer = pair.synth.muid();
    let ids: Vec<_> = (0..200)
        .map(|_| pair.host.get(peer, Property::of("DeviceInfo")))
        .collect();
    pair.run();
    for id in ids {
        match pair.host.next_event() {
            Some(Event::Answer {
                request, result, ..
            }) => {
                assert_eq!(request, id);
                assert!(result.unwrap().is_success());
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(pair.longest <= 128);
}

#[test]
fn subscribers_hear_of_changes() {
    let mut pair = Pair::new(Settings::default());
    let peer = pair.synth.muid();
    pair.host.subscribe(peer, Property::of("X-Patch"));
    let answer = pair.answer().unwrap();
    let id = answer.text("subscribeId").unwrap().to_owned();
    pair.synth
        .publish("X-Patch", None, Some(&json!({"cutoff": 5})));
    pair.run();
    match pair.host.next_event() {
        Some(Event::Update {
            subscription,
            property,
            ..
        }) => {
            assert_eq!(subscription, id);
            assert_eq!(property.json().unwrap(), json!({"cutoff": 5}));
        }
        other => panic!("{other:?}"),
    }
    pair.host.unsubscribe(peer, &id);
    assert!(pair.answer().unwrap().is_success());
    pair.synth.publish("X-Patch", None, None);
    pair.run();
    assert_eq!(pair.host.next_event(), None);
    assert_eq!(pair.synth.next_event(), None);
}

#[test]
fn profiles_turn_on_and_off() {
    let mut pair = Pair::new(Settings::default());
    let peer = pair.synth.muid();
    let target = Target::Channel(2);
    let mut profile = Profile {
        target,
        id: DRAWBARS,
        enabled: None,
    };
    pair.synth.add_profile(profile);
    pair.host.ask_profiles(peer, Target::FunctionBlock);
    pair.host.ask_profile(peer, target, DRAWBARS, Some(9));
    pair.host.ask_profile_details(peer, target, DRAWBARS, 1);
    pair.host.ask_profile(peer, target, DRAWBARS, None);
    pair.host
        .ask_profile(peer, Target::Group, DRAWBARS, Some(0));
    pair.run();
    let mut events = std::iter::from_fn(|| pair.host.next_event());
    assert_eq!(
        events.next(),
        Some(Event::ProfileAdded(peer, target, DRAWBARS))
    );
    let list = |target, disabled| {
        Some(Event::Profiles {
            peer,
            target,
            enabled: vec![],
            disabled,
        })
    };
    assert_eq!(events.next(), list(target, vec![DRAWBARS]));
    assert_eq!(events.next(), list(Target::FunctionBlock, vec![]));
    profile.enabled = Some(4);
    assert_eq!(events.next(), Some(Event::ProfileChanged { peer, profile }));
    assert!(matches!(events.next(), Some(Event::ProfileDetails { data, .. }) if data == [1, 2, 3]));
    profile.enabled = None;
    assert_eq!(events.next(), Some(Event::ProfileChanged { peer, profile }));
    match events.next() {
        Some(Event::Refused(_, response)) => {
            assert_eq!(
                (response.original, response.status),
                (0x22, Response::PROFILE_NOT_SUPPORTED)
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_report_tells_the_state() {
    let mut pair = Pair::new(Settings::default());
    let peer = pair.synth.muid();
    pair.host
        .ask_report(peer, Target::FunctionBlock, Report::ALL);
    pair.run();
    match pair.host.next_event() {
        Some(Event::ReportStarted(_, _, report)) => {
            assert_eq!(
                (report.system, report.controllers, report.notes),
                (0, 0x3F, 0x1F)
            );
        }
        other => panic!("{other:?}"),
    }
    let end = Event::ReportEnded(peer, Target::FunctionBlock);
    assert_eq!(pair.host.next_event(), Some(end));
    assert_eq!(pair.midi.len(), 2);
}

#[test]
fn a_silent_device_does_not_block() {
    let mut pair = Pair::new(Settings::default());
    let peer = pair.synth.muid();
    for asks_before in [false, true] {
        if asks_before {
            pair.host.get(peer, Property::of("DeviceInfo"));
            assert!(pair.answer().unwrap().is_success());
        }
        pair.host.get(peer, Property::of("X-Patch"));
        while pair.host.next_output().is_some() {}
        pair.host.tick(pair.now + Duration::from_secs(2));
        assert_eq!(pair.host.next_event(), None);
        pair.now += Duration::from_secs(4);
        pair.host.tick(pair.now);
        match pair.host.next_event() {
            Some(Event::Answer { result, .. }) => {
                assert_eq!(result, Err(RequestError::TimedOut));
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_shared_number_changes() {
    let mut pair = Pair::new(Settings::default());
    let old = pair.host.muid();
    let copy = Packet {
        target: Target::FunctionBlock,
        version: 2,
        source: old,
        destination: Muid::BROADCAST,
        message: Message::Profiles,
    };
    pair.host.receive(&copy.to_bytes(), pair.now);
    assert_ne!(pair.host.muid(), old);
    pair.run();
    assert_eq!(pair.synth.next_event(), Some(Event::Lost(old)));
    assert!(matches!(pair.host.next_event(), Some(Event::Lost(_))));
    assert_eq!(pair.host.next_event(), Some(Event::Renumbered));
}

#[test]
fn missing_parts_are_refused() {
    let mut pair = Pair::new(Settings::default());
    let (source, destination) = (pair.host.muid(), pair.synth.muid());
    let part = |number| Packet {
        target: Target::FunctionBlock,
        version: 2,
        source,
        destination,
        message: Message::Property(
            PropertyKind::Set,
            PropertyChunk {
                request: 5,
                header: if number == 1 {
                    br#"{"resource":"X-Patch"}"#.to_vec()
                } else {
                    Vec::new()
                },
                count: 3,
                number,
                body: b"1".to_vec(),
            },
        ),
    };
    let before = pair.patch.lock().unwrap().clone();
    pair.synth.receive(&part(1).to_bytes(), pair.now);
    pair.synth.receive(&part(3).to_bytes(), pair.now);
    let Some(Output::Sysex(bytes)) = pair.synth.next_output() else {
        panic!("no refusal");
    };
    match Packet::read(&bytes).unwrap().message {
        Message::Nak(response) => {
            assert_eq!(response.status, Response::CHUNKS_OUT_OF_ORDER);
            assert_eq!(response.details, [5, 3, 0, 0, 0]);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(*pair.patch.lock().unwrap(), before);
}

#[test]
fn a_device_of_version_1_gets_messages_that_it_knows() {
    let mut synth = Device::new(Settings::default());
    let old = Muid::new(0x123_4567).unwrap();
    let mut discovery = vec![0xF0, 0x7E, 0x7F, 0x0D, 0x70, 0x01];
    discovery.extend([0x67, 0x0A, 0x0D, 0x09, 0x7F, 0x7F, 0x7F, 0x7F]);
    discovery.extend([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
    discovery.extend([0x0C, 0, 4, 0, 0, 0xF7]);
    synth.receive(&discovery, Instant::now());
    let peer = *synth.peer(old).unwrap();
    assert_eq!(peer.identity.version, [8, 9, 10, 11]);
    assert_eq!((peer.max_sysex, peer.version), (512, 1));
    let Some(Output::Sysex(reply)) = synth.next_output() else {
        panic!("no reply");
    };
    assert_eq!(reply[4..6], [0x71, 0x01]);
    assert_eq!(reply.len(), 31);
}
