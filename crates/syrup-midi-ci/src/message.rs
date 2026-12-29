use std::ops::BitOr;

use crate::Muid;
use crate::property::{ascii, unescaped};
use crate::wire::{Reader, put_block, put_data, put_long, put_short};

const UNIVERSAL: u8 = 0x7E;
const MIDI_CI: u8 = 0x0D;
/// The message format of MIDI-CI 1.2.
pub(crate) const VERSION: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CiError {
    #[error("this is no MIDI-CI message")]
    NotCi,
    #[error("the message ends too early")]
    TooShort,
    #[error("the message type {0:#04X} is unknown")]
    Unknown(u8),
}

/// Which part of a device a message is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Target {
    /// From 0 to 15.
    Channel(u8),
    Group,
    FunctionBlock,
}

impl Target {
    fn read(byte: u8) -> Result<Self, CiError> {
        match byte {
            0..=15 => Ok(Self::Channel(byte)),
            0x7E => Ok(Self::Group),
            0x7F => Ok(Self::FunctionBlock),
            _ => Err(CiError::NotCi),
        }
    }

    fn byte(self) -> u8 {
        match self {
            Self::Channel(channel) => channel & 0xF,
            Self::Group => 0x7E,
            Self::FunctionBlock => 0x7F,
        }
    }
}

/// The parts of MIDI-CI that a device can do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Categories(pub u8);

impl Categories {
    pub const PROFILES: Self = Self(0x04);
    pub const PROPERTIES: Self = Self(0x08);
    pub const PROCESS_INQUIRY: Self = Self(0x10);

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for Categories {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Who made a device, with the numbers of its MIDI identity. All bytes have 7 bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Identity {
    pub manufacturer: [u8; 3],
    pub family: [u8; 2],
    pub model: [u8; 2],
    pub version: [u8; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProfileId(pub [u8; 5]);

impl ProfileId {
    /// A profile that the MIDI Association defines.
    pub const fn standard(bank: u8, number: u8, version: u8, level: u8) -> Self {
        Self([0x7E, bank, number, version, level])
    }
}

/// Which messages a report of the current state holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// 0 for no messages, 1 for values that differ from the default, and 127 for all.
    pub amount: u8,
    /// Bit 0 is MTC quarter frames, 1 the song position and 2 the song selection.
    pub system: u8,
    /// Bit 0 is pitch bend, 1 control changes, 2 registered and 3 assignable controllers, 4 the
    /// program and 5 the channel pressure.
    pub controllers: u8,
    /// Bit 0 is notes, 1 key pressure, 2 pitch bend, 3 registered and 4 assignable controllers of
    /// single notes.
    pub notes: u8,
}

impl Report {
    pub const ALL: Self = Self {
        amount: 0x7F,
        system: 0x07,
        controllers: 0x3F,
        notes: 0x1F,
    };

    /// What both reports hold.
    pub fn both(self, other: Self) -> Self {
        Self {
            amount: self.amount,
            system: self.system & other.system,
            controllers: self.controllers & other.controllers,
            notes: self.notes & other.notes,
        }
    }
}

/// The contents of an acknowledgement or a refusal.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Response {
    /// The type of the message that this answers.
    pub original: u8,
    pub status: u8,
    pub data: u8,
    pub details: [u8; 5],
    pub text: String,
}

impl Response {
    pub const WAIT: u8 = 0x10;
    pub const NOT_SUPPORTED: u8 = 0x01;
    pub const VERSION_NOT_SUPPORTED: u8 = 0x02;
    pub const TARGET_NOT_IN_USE: u8 = 0x03;
    pub const PROFILE_NOT_SUPPORTED: u8 = 0x04;
    pub const TERMINATED: u8 = 0x20;
    pub const CHUNKS_OUT_OF_ORDER: u8 = 0x21;
    pub const RETRY: u8 = 0x40;
    pub const MALFORMED: u8 = 0x41;
    pub const TIMED_OUT: u8 = 0x42;

    pub fn new(original: u8, status: u8) -> Self {
        Self {
            original,
            status,
            ..Self::default()
        }
    }

    fn read(reader: &mut Reader<'_>, version: u8) -> Result<Self, CiError> {
        if version < 2 {
            return Ok(Self::default());
        }
        Ok(Self {
            original: reader.byte()?,
            status: reader.byte()?,
            data: reader.byte()?,
            details: reader.array()?,
            text: unescaped(reader.block()?),
        })
    }

    fn write(&self, out: &mut Vec<u8>, version: u8) {
        if version >= 2 {
            put_data(out, &[self.original, self.status, self.data]);
            put_data(out, &self.details);
            put_block(out, ascii(&self.text).as_bytes());
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PropertyKind {
    Get,
    GetReply,
    Set,
    SetReply,
    Subscribe,
    SubscribeReply,
    Notify,
}

impl PropertyKind {
    const ALL: [(Self, u8); 7] = [
        (Self::Get, 0x34),
        (Self::GetReply, 0x35),
        (Self::Set, 0x36),
        (Self::SetReply, 0x37),
        (Self::Subscribe, 0x38),
        (Self::SubscribeReply, 0x39),
        (Self::Notify, 0x3F),
    ];

    pub(crate) fn number(self) -> u8 {
        let found = Self::ALL.iter().find(|(kind, _)| *kind == self);
        found.map_or(0, |(_, number)| *number)
    }

    /// The kind of the answer, for those that get one.
    pub fn reply(self) -> Option<Self> {
        match self {
            Self::Get => Some(Self::GetReply),
            Self::Set => Some(Self::SetReply),
            Self::Subscribe => Some(Self::SubscribeReply),
            _ => None,
        }
    }
}

/// One part of a property message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropertyChunk {
    pub request: u8,
    /// Only the first part has one.
    pub header: Vec<u8>,
    /// How many parts there are, or 0 when the sender does not know it yet.
    pub count: u16,
    /// Starts with 1.
    pub number: u16,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    Discovery {
        identity: Identity,
        categories: Categories,
        max_sysex: u32,
        output_path: u8,
    },
    DiscoveryReply {
        identity: Identity,
        categories: Categories,
        max_sysex: u32,
        output_path: u8,
        function_block: u8,
    },
    /// Asks for information about the endpoint. 0 asks for the product instance id.
    Endpoint(u8),
    EndpointReply(u8, Vec<u8>),
    Ack(Response),
    Nak(Response),
    /// A device leaves, or got a new number.
    Invalidate(Muid),
    Profiles,
    ProfilesReply {
        enabled: Vec<ProfileId>,
        disabled: Vec<ProfileId>,
    },
    /// Turns a profile on for a number of channels, which is 0 for groups and function blocks.
    ProfileOn(ProfileId, u16),
    ProfileOff(ProfileId),
    ProfileEnabled(ProfileId, u16),
    ProfileDisabled(ProfileId, u16),
    ProfileAdded(ProfileId),
    ProfileRemoved(ProfileId),
    ProfileDetails(ProfileId, u8),
    ProfileDetailsReply(ProfileId, u8, Vec<u8>),
    ProfileData(ProfileId, Vec<u8>),
    /// How many property requests the device handles at once, and its version of the rules.
    Properties {
        requests: u8,
        version: (u8, u8),
    },
    PropertiesReply {
        requests: u8,
        version: (u8, u8),
    },
    Property(PropertyKind, PropertyChunk),
    Process,
    /// Bit 0 is for reports of MIDI messages.
    ProcessReply(u8),
    Report(Report),
    ReportReply(Report),
    ReportEnd,
}

fn read_profiles(reader: &mut Reader<'_>) -> Result<Vec<ProfileId>, CiError> {
    let count = usize::from(reader.short()?);
    let bytes = reader.bytes(count * 5)?;
    let id = |bytes: &[u8]| ProfileId([bytes[0], bytes[1], bytes[2], bytes[3], bytes[4]]);
    Ok(bytes.chunks_exact(5).map(id).collect())
}

fn put_profiles(out: &mut Vec<u8>, profiles: &[ProfileId]) {
    let profiles = &profiles[..profiles.len().min(0x3FFF)];
    put_short(out, profiles.len() as u16);
    for profile in profiles {
        put_data(out, &profile.0);
    }
}

fn read_device(reader: &mut Reader<'_>) -> Result<(Identity, Categories, u32), CiError> {
    let identity = Identity {
        manufacturer: reader.array()?,
        family: reader.array()?,
        model: reader.array()?,
        version: reader.array()?,
    };
    Ok((identity, Categories(reader.byte()?), reader.long()?))
}

fn put_device(out: &mut Vec<u8>, identity: &Identity, categories: Categories, max_sysex: u32) {
    put_data(out, &identity.manufacturer);
    put_data(out, &identity.family);
    put_data(out, &identity.model);
    put_data(out, &identity.version);
    put_data(out, &[categories.0]);
    put_long(out, max_sysex);
}

impl Message {
    /// The byte that names the type, which is called sub-ID 2.
    pub fn number(&self) -> u8 {
        match self {
            Self::Profiles => 0x20,
            Self::ProfilesReply { .. } => 0x21,
            Self::ProfileOn(..) => 0x22,
            Self::ProfileOff(_) => 0x23,
            Self::ProfileEnabled(..) => 0x24,
            Self::ProfileDisabled(..) => 0x25,
            Self::ProfileAdded(_) => 0x26,
            Self::ProfileRemoved(_) => 0x27,
            Self::ProfileDetails(..) => 0x28,
            Self::ProfileDetailsReply(..) => 0x29,
            Self::ProfileData(..) => 0x2F,
            Self::Properties { .. } => 0x30,
            Self::PropertiesReply { .. } => 0x31,
            Self::Property(kind, _) => kind.number(),
            Self::Process => 0x40,
            Self::ProcessReply(_) => 0x41,
            Self::Report(_) => 0x42,
            Self::ReportReply(_) => 0x43,
            Self::ReportEnd => 0x44,
            Self::Discovery { .. } => 0x70,
            Self::DiscoveryReply { .. } => 0x71,
            Self::Endpoint(_) => 0x72,
            Self::EndpointReply(..) => 0x73,
            Self::Ack(_) => 0x7D,
            Self::Invalidate(_) => 0x7E,
            Self::Nak(_) => 0x7F,
        }
    }

    /// Reads what follows the header. Newer versions may add fields at the end, which this skips.
    pub fn read(header: &Header, bytes: &[u8]) -> Result<Self, CiError> {
        let mut reader = Reader(bytes);
        let reader = &mut reader;
        let is_new = header.version >= 2;
        if let Some((kind, _)) = PropertyKind::ALL
            .iter()
            .find(|kind| kind.1 == header.number)
        {
            let request = reader.byte()?;
            let chunk = PropertyChunk {
                request,
                header: reader.block()?.to_vec(),
                count: reader.short()?,
                number: reader.short()?,
                body: reader.block()?.to_vec(),
            };
            return Ok(Self::Property(*kind, chunk));
        }
        let message = match header.number {
            0x20 => Self::Profiles,
            0x21 => Self::ProfilesReply {
                enabled: read_profiles(reader)?,
                disabled: read_profiles(reader)?,
            },
            number @ 0x22..=0x27 => {
                let id = ProfileId(reader.array()?);
                let has_channels = is_new && number <= 0x25;
                let one = u16::from(matches!(header.target, Target::Channel(_)));
                let channels = if has_channels { reader.short()? } else { one };
                match number {
                    0x22 => Self::ProfileOn(id, channels),
                    0x23 => Self::ProfileOff(id),
                    0x24 => Self::ProfileEnabled(id, channels),
                    0x25 => Self::ProfileDisabled(id, channels),
                    0x26 => Self::ProfileAdded(id),
                    _ => Self::ProfileRemoved(id),
                }
            }
            0x28 => Self::ProfileDetails(ProfileId(reader.array()?), reader.byte()?),
            0x29 => {
                let id = ProfileId(reader.array()?);
                Self::ProfileDetailsReply(id, reader.byte()?, reader.block()?.to_vec())
            }
            0x2F => {
                let id = ProfileId(reader.array()?);
                let count = reader.long()? as usize;
                Self::ProfileData(id, reader.bytes(count)?.to_vec())
            }
            number @ (0x30 | 0x31) => {
                let requests = reader.byte()?;
                let version = if is_new {
                    (reader.byte()?, reader.byte()?)
                } else {
                    (0, 0)
                };
                if number == 0x30 {
                    Self::Properties { requests, version }
                } else {
                    Self::PropertiesReply { requests, version }
                }
            }
            0x40 => Self::Process,
            0x41 => Self::ProcessReply(reader.byte()?),
            number @ (0x42 | 0x43) => {
                let amount = if number == 0x42 { reader.byte()? } else { 0 };
                let [system, _, controllers, notes] = reader.array()?;
                let report = Report {
                    amount,
                    system,
                    controllers,
                    notes,
                };
                if number == 0x42 {
                    Self::Report(report)
                } else {
                    Self::ReportReply(report)
                }
            }
            0x44 => Self::ReportEnd,
            0x70 => {
                let (identity, categories, max_sysex) = read_device(reader)?;
                Self::Discovery {
                    identity,
                    categories,
                    max_sysex,
                    output_path: if is_new { reader.byte()? } else { 0 },
                }
            }
            0x71 => {
                let (identity, categories, max_sysex) = read_device(reader)?;
                Self::DiscoveryReply {
                    identity,
                    categories,
                    max_sysex,
                    output_path: if is_new { reader.byte()? } else { 0 },
                    function_block: if is_new { reader.byte()? } else { 0x7F },
                }
            }
            0x72 => Self::Endpoint(reader.byte()?),
            0x73 => Self::EndpointReply(reader.byte()?, reader.block()?.to_vec()),
            0x7D => Self::Ack(Response::read(reader, header.version)?),
            0x7E => Self::Invalidate(Muid::new(reader.long()?).ok_or(CiError::TooShort)?),
            0x7F => Self::Nak(Response::read(reader, header.version)?),
            other => return Err(CiError::Unknown(other)),
        };
        Ok(message)
    }

    fn write(&self, out: &mut Vec<u8>, version: u8) {
        let is_new = version >= 2;
        match self {
            Self::Profiles | Self::Process | Self::ReportEnd => {}
            Self::ProfilesReply { enabled, disabled } => {
                put_profiles(out, enabled);
                put_profiles(out, disabled);
            }
            Self::ProfileOn(id, channels)
            | Self::ProfileEnabled(id, channels)
            | Self::ProfileDisabled(id, channels) => {
                put_data(out, &id.0);
                if is_new {
                    put_short(out, *channels);
                }
            }
            Self::ProfileOff(id) => {
                put_data(out, &id.0);
                if is_new {
                    put_short(out, 0);
                }
            }
            Self::ProfileAdded(id) | Self::ProfileRemoved(id) => put_data(out, &id.0),
            Self::ProfileDetails(id, item) => {
                put_data(out, &id.0);
                put_data(out, &[*item]);
            }
            Self::ProfileDetailsReply(id, item, data) => {
                put_data(out, &id.0);
                put_data(out, &[*item]);
                put_block(out, data);
            }
            Self::ProfileData(id, data) => {
                put_data(out, &id.0);
                put_long(out, data.len() as u32);
                put_data(out, data);
            }
            Self::Properties { requests, version }
            | Self::PropertiesReply { requests, version } => {
                put_data(out, &[*requests]);
                if is_new {
                    put_data(out, &[version.0, version.1]);
                }
            }
            Self::Property(_, chunk) => {
                put_data(out, &[chunk.request]);
                put_block(out, &chunk.header);
                put_short(out, chunk.count);
                put_short(out, chunk.number);
                put_block(out, &chunk.body);
            }
            Self::ProcessReply(features) => put_data(out, &[*features]),
            Self::Report(report) => put_data(
                out,
                &[
                    report.amount,
                    report.system,
                    0,
                    report.controllers,
                    report.notes,
                ],
            ),
            Self::ReportReply(report) => {
                put_data(out, &[report.system, 0, report.controllers, report.notes]);
            }
            Self::Discovery {
                identity,
                categories,
                max_sysex,
                output_path,
            } => {
                put_device(out, identity, *categories, *max_sysex);
                if is_new {
                    put_data(out, &[*output_path]);
                }
            }
            Self::DiscoveryReply {
                identity,
                categories,
                max_sysex,
                output_path,
                function_block,
            } => {
                put_device(out, identity, *categories, *max_sysex);
                if is_new {
                    put_data(out, &[*output_path, *function_block]);
                }
            }
            Self::Endpoint(status) => put_data(out, &[*status]),
            Self::EndpointReply(status, data) => {
                put_data(out, &[*status]);
                put_block(out, data);
            }
            Self::Ack(response) | Self::Nak(response) => response.write(out, version),
            Self::Invalidate(muid) => put_long(out, muid.number()),
        }
    }
}

/// What every message starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub target: Target,
    /// The type of the message, which is called sub-ID 2.
    pub number: u8,
    pub version: u8,
    pub source: Muid,
    pub destination: Muid,
}

impl Header {
    /// Reads the header and returns the bytes after it. `F0` and `F7` may be there.
    pub fn read(bytes: &[u8]) -> Result<(Self, &[u8]), CiError> {
        let bytes = bytes.strip_prefix(&[0xF0]).unwrap_or(bytes);
        let bytes = bytes.strip_suffix(&[0xF7]).unwrap_or(bytes);
        if bytes.iter().any(|byte| *byte > 0x7F) {
            return Err(CiError::NotCi);
        }
        let mut reader = Reader(bytes);
        let [universal, target, midi_ci, number, version] = reader.array()?;
        if (universal, midi_ci) != (UNIVERSAL, MIDI_CI) {
            return Err(CiError::NotCi);
        }
        let mut muid = || Muid::new(reader.long()?).ok_or(CiError::NotCi);
        let header = Self {
            target: Target::read(target)?,
            number,
            version,
            source: muid()?,
            destination: muid()?,
        };
        Ok((header, reader.0))
    }
}

/// A whole message with its addresses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packet {
    pub target: Target,
    pub version: u8,
    pub source: Muid,
    pub destination: Muid,
    pub message: Message,
}

impl Packet {
    /// Reads a system exclusive message, with or without its `F0` and `F7`.
    pub fn read(bytes: &[u8]) -> Result<Self, CiError> {
        let (header, rest) = Header::read(bytes)?;
        Ok(Self {
            target: header.target,
            version: header.version,
            source: header.source,
            destination: header.destination,
            message: Message::read(&header, rest)?,
        })
    }

    /// The system exclusive message, with its `F0` and `F7`.
    pub fn to_bytes(&self) -> Vec<u8> {
        let number = self.message.number();
        let mut out = vec![0xF0, UNIVERSAL, self.target.byte(), MIDI_CI, number];
        put_data(&mut out, &[self.version]);
        put_long(&mut out, self.source.number());
        put_long(&mut out, self.destination.number());
        self.message.write(&mut out, self.version);
        out.push(0xF7);
        out
    }
}
