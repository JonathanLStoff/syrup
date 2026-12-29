//! Writes small valid files for every fuzz target into `fuzz/corpus`, so that fuzzing starts
//! behind the first checks of each format.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use syrup_audio_basics::{AudioBuffer, ChannelSet, ChannelsMut};
use syrup_audio_formats::{AudioFormatManager, WriteOptions};
use syrup_audio_processors_headless::host_presets::{save_au_preset, save_vst3_preset};
use syrup_audio_processors_headless::{Preset, PresetInfo, PresetManager, save_state};
use syrup_core::{archive, json};
use syrup_cryptography::{ed25519, rsa};
use syrup_data_structures::Tree;
use syrup_fuzz::{PLUGIN_ID, plugin};
use syrup_graphics::{Image, ImageFormat};
use syrup_midi_ci as ci;
use syrup_osc::{Bundle, Message, Packet, Time, Value, encode};

type Done = Result<(), Box<dyn Error>>;

const FRAMES: usize = 3000;
/// One silent stereo frame of MPEG-1 Layer 3 at 128 kbit/s and 44.1 kHz.
const MP3_HEADER: [u8; 4] = [0xFF, 0xFB, 0x90, 0x64];
const MP3_FRAME: usize = 417;
/// An archive with the file `a.txt`, which holds `syrup`.
const ZIP: &[u8] = b"PK\x03\x04\x14\0\0\0\0\0\0\0\x21\0\xa5\xc2\x5f\x3b\x05\0\0\0\x05\0\0\0\x05\0\0\0a.txtsyrup\
PK\x01\x02\x14\0\x14\0\0\0\0\0\0\0\x21\0\xa5\xc2\x5f\x3b\x05\0\0\0\x05\0\0\0\x05\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0a.txt\
PK\x05\x06\0\0\0\0\x01\0\x01\0\x33\0\0\0\x28\0\0\0\0\0";

struct Corpus(PathBuf);

impl Corpus {
    fn folder(&self, target: &str) -> std::io::Result<PathBuf> {
        let folder = self.0.join(target);
        fs::create_dir_all(&folder)?;
        Ok(folder)
    }

    fn add(&self, target: &str, name: &str, contents: impl AsRef<[u8]>) -> std::io::Result<()> {
        fs::write(self.folder(target)?.join(name), contents)
    }
}

fn audio(corpus: &Corpus) -> Done {
    let folder = corpus.folder("audio")?;
    let formats = AudioFormatManager::new();
    for (channels, name) in [(ChannelSet::Mono, "mono"), (ChannelSet::Stereo, "stereo")] {
        let mut sound = AudioBuffer::new(channels.channels(), FRAMES);
        for channel in 0..channels.channels() {
            for (index, sample) in sound.channel_mut(channel).iter_mut().enumerate() {
                *sample = (index as f32 * 0.05).sin() * 0.5;
            }
        }
        for extension in ["wav", "aiff", "flac", "opus", "ogg"] {
            let path = folder.join(format!("{name}.{extension}"));
            let mut writer = formats.create(path, &WriteOptions::new(48_000, channels))?;
            writer.write(&sound)?;
            writer.finish()?;
        }
        if cfg!(target_os = "macos") {
            for extension in ["m4a", "caf"] {
                let path = folder.join(format!("{name}.{extension}"));
                let options = WriteOptions::new(48_000, channels);
                let mut writer = formats.create(path, &options)?;
                writer.write(&sound)?;
                writer.finish()?;
            }
        }
    }
    let mut frame = MP3_HEADER.to_vec();
    frame.resize(MP3_FRAME, 0);
    corpus.add("audio", "silence.mp3", frame.repeat(4))?;
    Ok(())
}

fn trees(corpus: &Corpus) -> Done {
    let tree = Tree::new("plugin");
    tree.set("name", "Syrup");
    tree.set("gain", 0.5);
    tree.set("voices", 8_i64);
    tree.set("soft", true);
    tree.push(&Tree::new("window"))?;
    let data = tree.to_data();
    corpus.add("tree", "tree", data.to_bytes()?)?;
    corpus.add("json", "tree", json::to_text(&data.to_json()))?;
    corpus.add("json", "values", r#"{"a":[1,-2.5e3,true,null,"\u00e9\n"]}"#)?;
    corpus.add(
        "json",
        "long-number",
        "333333333000000000000000000000000846650000000278333333333333.333333",
    )?;
    corpus.add("xml", "tree", data.to_xml().to_text()?)?;
    corpus.add(
        "xml",
        "parts",
        "<?xml version=\"1.0\"?><a b=\"&lt;1\"><!-- c --><d/>e&#x41;<![CDATA[<f>]]></a>",
    )?;
    Ok(())
}

fn states(corpus: &Corpus) -> Done {
    let (plugin, params) = plugin();
    corpus.add("state", "state", save_state(&params, b"extra"))?;
    corpus.add("state", "vstpreset", save_vst3_preset(&plugin, &params))?;
    corpus.add(
        "state",
        "aupreset",
        save_au_preset(&plugin, &params, "Warm")?,
    )?;
    let presets = PresetManager::in_folders(PLUGIN_ID, PathBuf::new(), PathBuf::new());
    let preset = Preset {
        info: PresetInfo::named("Warm"),
        params: [("gain".to_owned(), -6.0), ("voices".to_owned(), 4.0)].into(),
        data: json::Value::Null,
    };
    corpus.add("preset", "preset", presets.encode(&preset))?;
    Ok(())
}

fn messages(corpus: &Corpus) -> Done {
    let message = Packet::Message(Message {
        addr: "/syrup/gain/1".to_owned(),
        args: vec![
            Value::Float(0.5),
            Value::Int(3),
            Value::String("on".to_owned()),
            Value::Blob(vec![1, 2, 3]),
        ],
    });
    corpus.add("osc", "message", encode(&message)?)?;
    let bundle = Packet::Bundle(Bundle {
        timetag: Time {
            seconds: 0,
            fractional: 1,
        },
        content: vec![message],
    });
    corpus.add("osc", "bundle", encode(&bundle)?)?;
    let stream = [
        0x90, 60, 100, 61, 90, 0xF8, 0xF0, 1, 2, 3, 0xF7, 0xE0, 0, 64, 0xF1, 5,
    ];
    corpus.add("midi", "stream", stream)?;
    let packets: [u32; 6] = [
        0x2090_3C64,
        0x3016_0102,
        0x0304_0506,
        0x3031_0700,
        0,
        0x10F8_0000,
    ];
    corpus.add("midi", "packets", packets.map(u32::to_be_bytes).concat())?;
    Ok(())
}

fn device_messages(corpus: &Corpus) -> Done {
    let muid = ci::Muid::random();
    let id = ci::ProfileId::standard(0, 1, 1, 1);
    let part = |kind, number, header: &str| {
        let chunk = ci::PropertyChunk {
            request: 1,
            header: header.as_bytes().to_vec(),
            count: 2,
            number,
            body: b"[1,".to_vec(),
        };
        ci::Message::Property(kind, chunk)
    };
    use ci::PropertyKind::{Get, GetReply, Set, Subscribe};
    let messages = [
        (
            "profiles",
            vec![ci::Message::Profiles, ci::Message::ProfileOn(id, 1)],
        ),
        (
            "report",
            vec![ci::Message::Process, ci::Message::Report(ci::Report::ALL)],
        ),
        (
            "get",
            vec![
                part(Get, 1, r#"{"resource":"DeviceInfo"}"#),
                part(Get, 2, ""),
                part(GetReply, 1, r#"{"status":200}"#),
            ],
        ),
        (
            "set",
            vec![
                part(
                    Set,
                    1,
                    r#"{"resource":"X","mutualEncoding":"zlib+Mcoded7"}"#,
                ),
                part(Set, 2, ""),
            ],
        ),
        (
            "subscribe",
            vec![
                part(Subscribe, 1, r#"{"command":"start","resource":"X"}"#),
                part(Subscribe, 2, ""),
                ci::Message::PropertiesReply {
                    requests: 2,
                    version: (0, 0),
                },
                ci::Message::Nak(ci::Response::new(0x38, ci::Response::TIMED_OUT)),
            ],
        ),
    ];
    for (name, messages) in messages {
        let bytes = messages.into_iter().flat_map(|message| {
            let packet = ci::Packet {
                target: ci::Target::FunctionBlock,
                version: 2,
                source: muid,
                destination: muid,
                message,
            };
            packet.to_bytes()
        });
        corpus.add("midi_ci", name, bytes.collect::<Vec<_>>())?;
    }
    Ok(())
}

const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 80 60"><defs><linearGradient id="l"><stop stop-color="red"/><stop offset="1" stop-opacity=".3"/></linearGradient><radialGradient id="r" fx=".3"><stop stop-color="#fff"/><stop offset="1"/></radialGradient><clipPath id="c"><circle cx="40" cy="30" r="20"/></clipPath><mask id="m"><rect width="80" height="60" fill="url(#r)"/></mask><filter id="f"><feGaussianBlur stdDeviation="3"/></filter><pattern id="p" width="8" height="8"><path d="M1 1h4v4z"/></pattern></defs><g clip-path="url(#c)" opacity=".5"><rect width="60" height="40" rx="4" fill="url(#l)" stroke="url(#r)" stroke-width="3" stroke-dasharray="4 2"/></g><rect width="40" height="30" mask="url(#m)" filter="url(#f)" fill="url(#p)" transform="rotate(9)"/><text x="8" y="38" font-size="20">Ab</text></svg>"##;

fn keys(corpus: &Corpus) -> Done {
    let key = rsa::PrivateKey::generate(2048)?;
    corpus.add("keys", "private.pem", key.to_pem()?)?;
    corpus.add("keys", "public.pem", key.public_key().to_pem()?)?;
    let key = ed25519::PrivateKey::generate()?;
    let signed = [
        key.public_key().to_bytes().as_slice(),
        &key.sign(b"message"),
        b"message",
    ]
    .concat();
    corpus.add("keys", "signature", signed)?;
    Ok(())
}

fn main() -> Done {
    let corpus = Corpus(Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus"));
    audio(&corpus)?;
    trees(&corpus)?;
    states(&corpus)?;
    messages(&corpus)?;
    device_messages(&corpus)?;
    keys(&corpus)?;
    let picture = Image::from_rgba(4, 3, (0..48).map(|byte| byte * 5).collect())?;
    for (name, format) in [
        ("png", ImageFormat::Png),
        ("gif", ImageFormat::Gif),
        ("jpeg", ImageFormat::Jpeg { quality: 80 }),
    ] {
        corpus.add("image", name, picture.encode(format)?)?;
    }
    corpus.add("svg", "effects", SVG)?;
    corpus.add("archive", "gzip", archive::gzip(b"syrup syrup syrup")?)?;
    corpus.add("archive", "zip", ZIP)?;
    Ok(())
}
