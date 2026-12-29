use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime};

use rosc::{OscMessage, OscPacket, OscType};

use crate::{MAX_PACKET, OscError, decode, encode, time_from};

const POLL: Duration = Duration::from_millis(50);
const CONNECT_WAIT: Duration = Duration::from_secs(3);
const MOST_CONNECTIONS: usize = 32;

#[derive(Debug)]
enum Link {
    Udp(UdpSocket),
    Tcp(TcpStream),
}

/// Sends messages to one address.
#[derive(Debug)]
pub struct OscSender(Link);

fn first(target: impl ToSocketAddrs) -> io::Result<SocketAddr> {
    let mut addresses = target.to_socket_addrs()?;
    addresses
        .next()
        .ok_or_else(|| io::ErrorKind::NotFound.into())
}

impl OscSender {
    /// Sends over UDP, which is fast but can lose messages.
    pub fn udp(target: impl ToSocketAddrs) -> io::Result<Self> {
        let target = first(target)?;
        let socket = match target {
            SocketAddr::V4(_) => UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)),
            SocketAddr::V6(_) => UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0)),
        }?;
        socket.connect(target)?;
        Ok(Self(Link::Udp(socket)))
    }

    /// Sends over TCP, with the length in front of each packet as in OSC 1.0.
    pub fn tcp(target: impl ToSocketAddrs) -> io::Result<Self> {
        let stream = TcpStream::connect_timeout(&first(target)?, CONNECT_WAIT)?;
        stream.set_nodelay(true)?;
        stream.set_write_timeout(Some(CONNECT_WAIT))?;
        Ok(Self(Link::Tcp(stream)))
    }

    pub fn send(&mut self, address: &str, values: Vec<OscType>) -> Result<(), OscError> {
        self.send_packet(&OscPacket::Message(OscMessage {
            addr: address.to_owned(),
            args: values,
        }))
    }

    pub fn send_packet(&mut self, packet: &OscPacket) -> Result<(), OscError> {
        let bytes = encode(packet)?;
        match &mut self.0 {
            Link::Udp(socket) => {
                socket.send(&bytes)?;
            }
            Link::Tcp(stream) => {
                let length = (bytes.len() as u32).to_be_bytes();
                stream.write_all(&[length.as_slice(), &bytes].concat())?;
            }
        }
        Ok(())
    }
}

/// A message that arrived.
#[derive(Clone, Debug)]
pub struct Received {
    /// Its address can be a pattern. Compare it with [`crate::matches`].
    pub message: OscMessage,
    /// When it should take effect, or `None` for immediately.
    pub time: Option<SystemTime>,
    pub from: SocketAddr,
}

type Listen = dyn Fn(Received) + Send + Sync;

struct Shared {
    listen: Box<Listen>,
    is_stopping: AtomicBool,
    connections: AtomicUsize,
}

impl Shared {
    fn runs(&self) -> bool {
        !self.is_stopping.load(Ordering::Relaxed)
    }

    fn deliver(&self, packet: OscPacket, time: Option<SystemTime>, from: SocketAddr) {
        match packet {
            OscPacket::Message(message) => (self.listen)(Received {
                message,
                time,
                from,
            }),
            OscPacket::Bundle(bundle) => {
                let time = time_from(bundle.timetag);
                for packet in bundle.content {
                    self.deliver(packet, time, from);
                }
            }
        }
    }
}

/// Receives messages on its own thread until it is dropped.
///
/// `listen` runs on that thread. Use `syrup::events::call_async` there to reach the interface.
/// Listen on `127.0.0.1` unless other machines should have access, because OSC has no passwords.
pub struct OscReceiver {
    shared: Arc<Shared>,
    address: SocketAddr,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for OscReceiver {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OscReceiver")
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

fn is_pause(error: &io::Error) -> bool {
    use io::ErrorKind::{Interrupted, TimedOut, WouldBlock};
    matches!(error.kind(), WouldBlock | TimedOut | Interrupted)
}

impl OscReceiver {
    /// Receives over UDP. Port 0 picks a free one.
    pub fn udp(
        address: impl ToSocketAddrs,
        listen: impl Fn(Received) + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let socket = UdpSocket::bind(address)?;
        socket.set_read_timeout(Some(POLL))?;
        Self::start(socket.local_addr()?, listen, move |shared| {
            let mut bytes = vec![0; MAX_PACKET];
            while shared.runs() {
                match socket.recv_from(&mut bytes) {
                    Ok((length, from)) => match decode(&bytes[..length]) {
                        Ok(packet) => shared.deliver(packet, None, from),
                        Err(error) => tracing::debug!(%from, %error, "ignored an OSC packet"),
                    },
                    Err(error) if is_pause(&error) => {}
                    Err(error) => {
                        tracing::debug!(%error, "could not receive an OSC packet");
                        thread::sleep(Duration::from_millis(1));
                    }
                }
            }
        })
    }

    /// Accepts TCP connections that put the length in front of each packet, as in OSC 1.0.
    pub fn tcp(
        address: impl ToSocketAddrs,
        listen: impl Fn(Received) + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let listener = TcpListener::bind(address)?;
        listener.set_nonblocking(true)?;
        Self::start(listener.local_addr()?, listen, move |shared| {
            while shared.runs() {
                match listener.accept() {
                    Ok((stream, from)) => accept(shared, stream, from),
                    Err(error) => {
                        if !is_pause(&error) {
                            tracing::debug!(%error, "could not accept an OSC connection");
                        }
                        thread::sleep(POLL);
                    }
                }
            }
            while shared.connections.load(Ordering::Acquire) > 0 {
                thread::sleep(Duration::from_millis(1));
            }
        })
    }

    fn start(
        address: SocketAddr,
        listen: impl Fn(Received) + Send + Sync + 'static,
        run: impl FnOnce(&Arc<Shared>) + Send + 'static,
    ) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            listen: Box::new(listen),
            is_stopping: AtomicBool::new(false),
            connections: AtomicUsize::new(0),
        });
        let thread = thread::Builder::new().name("syrup-osc".to_owned()).spawn({
            let shared = Arc::clone(&shared);
            move || run(&shared)
        })?;
        Ok(Self {
            shared,
            address,
            thread: Some(thread),
        })
    }

    /// Where it listens, with the port that was picked.
    pub fn address(&self) -> SocketAddr {
        self.address
    }
}

impl Drop for OscReceiver {
    fn drop(&mut self) {
        self.shared.is_stopping.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            if thread.thread().id() != thread::current().id() {
                let _ = thread.join();
            }
        }
    }
}

struct Connection(Arc<Shared>);

impl Drop for Connection {
    fn drop(&mut self) {
        self.0.connections.fetch_sub(1, Ordering::Release);
    }
}

fn accept(shared: &Arc<Shared>, stream: TcpStream, from: SocketAddr) {
    if shared.connections.fetch_add(1, Ordering::Relaxed) >= MOST_CONNECTIONS {
        shared.connections.fetch_sub(1, Ordering::Release);
        tracing::warn!(%from, "refused an OSC connection because too many are open");
        return;
    }
    let connection = Connection(Arc::clone(shared));
    let started = thread::Builder::new()
        .name("syrup-osc-tcp".to_owned())
        .spawn(move || {
            if let Err(error) = receive(&connection.0, stream, from) {
                tracing::debug!(%from, %error, "closed an OSC connection");
            }
        });
    if let Err(error) = started {
        tracing::warn!(%error, "could not start a thread for an OSC connection");
    }
}

fn receive(shared: &Shared, mut stream: TcpStream, from: SocketAddr) -> Result<(), OscError> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(POLL))?;
    let mut bytes = Vec::new();
    loop {
        let mut length = [0; 4];
        if !fill(shared, &mut stream, &mut length)? {
            return Ok(());
        }
        let length = u32::from_be_bytes(length) as usize;
        if length > MAX_PACKET {
            return Err(OscError::TooLarge(length));
        }
        bytes.resize(length, 0);
        if !fill(shared, &mut stream, &mut bytes)? {
            return Ok(());
        }
        shared.deliver(decode(&bytes)?, None, from);
    }
}

/// Reads until `bytes` is full. Returns `false` when the connection or the receiver ends.
fn fill(shared: &Shared, stream: &mut TcpStream, bytes: &mut [u8]) -> io::Result<bool> {
    let mut done = 0;
    while done < bytes.len() {
        if !shared.runs() {
            return Ok(false);
        }
        match stream.read(&mut bytes[done..]) {
            Ok(0) => return Ok(false),
            Ok(count) => done += count,
            Err(error) if is_pause(&error) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(true)
}
