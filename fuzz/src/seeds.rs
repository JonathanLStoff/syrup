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
    keys(&corpus)?;
    let picture = Image::from_rgba(4, 3, (0..48).map(|byte| byte * 5).collect())?;
    for (name, format) in [
        ("png", ImageFormat::Png),
        ("gif", ImageFormat::Gif),
        ("jpeg", ImageFormat::Jpeg { quality: 80 }),
    ] {
        corpus.add("image", name, picture.encode(format)?)?;
    }
    corpus.add("archive", "gzip", archive::gzip(b"syrup syrup syrup")?)?;
    corpus.add("archive", "zip", ZIP)?;
    Ok(())
}
