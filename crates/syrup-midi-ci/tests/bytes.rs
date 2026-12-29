use syrup_midi_ci::{
    Header, Message, Muid, Packet, ProfileId, PropertyChunk, PropertyKind, Report, Response, Target,
};

const ID: ProfileId = ProfileId([0x7E, 1, 2, 3, 4]);

fn check(target: Target, message: Message, number: u8, body: &[u8]) {
    let packet = Packet {
        target,
        version: 2,
        source: Muid::new(1).unwrap(),
        destination: Muid::new(0x0FE0_4001).unwrap(),
        message,
    };
    let device = match target {
        Target::Channel(channel) => channel,
        Target::Group => 0x7E,
        Target::FunctionBlock => 0x7F,
    };
    let mut bytes = vec![0xF0, 0x7E, device, 0x0D, number, 2];
    bytes.extend([1, 0, 0, 0, 1, 0, 1, 0x7F]);
    bytes.extend(body);
    bytes.push(0xF7);
    assert_eq!(packet.to_bytes(), bytes);
    assert_eq!(Packet::read(&bytes), Ok(packet));
    for end in 0..bytes.len() - 1 {
        assert!(Packet::read(&bytes[..end]).is_err() || body.is_empty());
    }
}

#[test]
fn every_message_has_the_bytes_of_the_standard() {
    let block = Target::FunctionBlock;
    check(Target::Group, Message::Profiles, 0x20, &[]);
    let lists = Message::ProfilesReply {
        enabled: vec![ID],
        disabled: vec![],
    };
    check(
        Target::Channel(3),
        lists,
        0x21,
        &[1, 0, 0x7E, 1, 2, 3, 4, 0, 0],
    );
    let on = Message::ProfileOn(ID, 130);
    check(
        Target::Channel(0),
        on,
        0x22,
        &[0x7E, 1, 2, 3, 4, 0x02, 0x01],
    );
    check(
        block,
        Message::ProfileOff(ID),
        0x23,
        &[0x7E, 1, 2, 3, 4, 0, 0],
    );
    check(
        block,
        Message::ProfileRemoved(ID),
        0x27,
        &[0x7E, 1, 2, 3, 4],
    );
    let data = Message::ProfileData(ID, vec![9]);
    check(block, data, 0x2F, &[0x7E, 1, 2, 3, 4, 1, 0, 0, 0, 9]);
    let properties = Message::Properties {
        requests: 4,
        version: (0, 0),
    };
    check(block, properties, 0x30, &[4, 0, 0]);
    let chunk = PropertyChunk {
        request: 7,
        header: b"{}".to_vec(),
        count: 1,
        number: 1,
        body: b"abc".to_vec(),
    };
    let bytes = [7, 2, 0, b'{', b'}', 1, 0, 1, 0, 3, 0, b'a', b'b', b'c'];
    check(
        block,
        Message::Property(PropertyKind::GetReply, chunk),
        0x35,
        &bytes,
    );
    let report = Report::ALL;
    check(
        block,
        Message::Report(report),
        0x42,
        &[0x7F, 7, 0, 0x3F, 0x1F],
    );
    let reply = Report {
        amount: 0,
        ..report
    };
    check(
        block,
        Message::ReportReply(reply),
        0x43,
        &[7, 0, 0x3F, 0x1F],
    );
    let nak = Response {
        details: [5, 0, 0, 0, 0],
        text: "é".to_owned(),
        ..Response::new(0x34, Response::MALFORMED)
    };
    let bytes = [
        0x34, 0x41, 0, 5, 0, 0, 0, 0, 6, 0, b'\\', b'u', b'0', b'0', b'e', b'9',
    ];
    check(block, Message::Nak(nak), 0x7F, &bytes);
    let gone = Message::Invalidate(Muid::BROADCAST);
    check(block, gone, 0x7E, &[0x7F; 4]);
}

#[test]
fn other_messages_are_no_midi_ci() {
    for bytes in [&[][..], &[0xF0, 0x7E, 0x7F, 6, 1, 0xF7], &[0x90, 60, 100]] {
        assert!(Header::read(bytes).is_err());
    }
}
