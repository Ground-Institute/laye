//! libp2p Swarm construction + drive task. Cfg-gated transport per target;
//! everything else is shared.

use crate::{NetError, NetEvent};
use futures::channel::mpsc;
use futures::{FutureExt, StreamExt, select_biased};
use laye_protocol::{PeerId, Topic};
use libp2p::core::transport::ListenerId;
use libp2p::core::transport::Transport as _;
use libp2p::core::upgrade;
use libp2p::swarm::{NetworkBehaviour, SwarmEvent};
use libp2p::{Swarm, SwarmBuilder, gossipsub, identify};
use libp2p_connection_limits as connection_limits;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(NetworkBehaviour)]
pub(crate) struct LayeBehaviour {
    pub(crate) gossipsub: gossipsub::Behaviour,
    pub(crate) identify: identify::Behaviour,
    pub(crate) connection_limits: connection_limits::Behaviour,
}

/// 「[Opus 5.5] How often gossipsub keeps its mesh: a handful of peers, whose mesh hardly changes.」
const HEARTBEAT: Duration = Duration::from_secs(180);

/// How many peers a listening peer holds at once, and how many it lets
/// handshake at once.
const MAX_INCOMING: u32 = 256;
const MAX_PENDING_INCOMING: u32 = 64;

pub(crate) enum Cmd {
    Publish { topic: Topic, bytes: Vec<u8> },
    Subscribe(Topic),
    Unsubscribe(Topic),
}

/// 「[Opus 5.6] A swarm, and what did not go as it should while it still began.」
pub(crate) type Begun = (Swarm<LayeBehaviour>, Option<NetError>);

pub(crate) fn build_swarm(
    keypair: libp2p::identity::Keypair,
    identify_protocol: String,
    listening: bool,
) -> Result<Begun, NetError> {
    let behaviour = build_behaviour(&keypair, identify_protocol, listening)?;
    build_swarm_with_transport(keypair, behaviour)
}

/// A peer in wasm32 that takes the connections its host hands in.
#[cfg(target_arch = "wasm32")]
pub(crate) fn build_accepting_swarm(
    keypair: libp2p::identity::Keypair,
    identify_protocol: String,
    taken: crate::accept::Taken,
) -> Result<Swarm<LayeBehaviour>, NetError> {
    let behaviour = build_behaviour(&keypair, identify_protocol, true)?;
    let noise = libp2p::noise::Config::new(&keypair).map_err(|e| NetError::ProviderInternal {
        reason: format!("noise config from keypair: {e}"),
    })?;
    let swarm = SwarmBuilder::with_existing_identity(keypair)
        .with_wasm_bindgen()
        .with_other_transport(move |_key| {
            taken
                .upgrade(upgrade::Version::V1)
                .authenticate(noise)
                .multiplex(libp2p::yamux::Config::default())
                .map(|(p, m), _| (p, libp2p::core::muxing::StreamMuxerBox::new(m)))
                .boxed()
        })
        .map_err(|e| NetError::ProviderInternal {
            reason: format!("swarm transport: {e}"),
        })?
        .with_behaviour(|_key| behaviour)
        .map_err(|e| NetError::ProviderInternal {
            reason: format!("swarm behaviour: {e}"),
        })?
        .with_swarm_config(|c| c.with_idle_connection_timeout(Duration::from_secs(60)))
        .build();
    Ok(swarm)
}

fn build_behaviour(
    keypair: &libp2p::identity::Keypair,
    identify_protocol: String,
    listening: bool,
) -> Result<LayeBehaviour, NetError> {
    // "2. Heartbeat every few minutes instead of every second."
    // "approved"
    let gossipsub_config = gossipsub::ConfigBuilder::default()
        .heartbeat_interval(HEARTBEAT)
        .validation_mode(gossipsub::ValidationMode::Strict)
        .build()
        .map_err(|e| NetError::ProviderInternal {
            reason: format!("gossipsub config: {e}"),
        })?;
    let gossipsub_b = gossipsub::Behaviour::new(
        gossipsub::MessageAuthenticity::Signed(keypair.clone()),
        gossipsub_config,
    )
    .map_err(|e| NetError::ProviderInternal {
        reason: format!("gossipsub behaviour: {e}"),
    })?;

    let identify_b =
        identify::Behaviour::new(identify::Config::new(identify_protocol, keypair.public()));

    // "agreed, it seems useless"
    // 「[Opus 5.5] No ping: every 5 s it sent a frame each way on every connection, C's」
    // 「[Opus 5.5] included, and said nothing the connection itself does not.」

    // "relaye is dead. Make laye-net able to accept connections"
    //
    // A client keeps one connection out and takes none in. A peer that
    // listens is what others connect to, so it takes them, up to a number
    // that a stream of fresh keypairs cannot get past.
    let conn_limits = if listening {
        connection_limits::ConnectionLimits::default()
            .with_max_established_per_peer(Some(1))
            .with_max_established_incoming(Some(MAX_INCOMING))
            .with_max_pending_incoming(Some(MAX_PENDING_INCOMING))
            .with_max_established(Some(MAX_INCOMING))
    } else {
        connection_limits::ConnectionLimits::default()
            .with_max_established_outgoing(Some(1))
            .with_max_established_incoming(Some(0))
            .with_max_established_per_peer(Some(1))
            .with_max_pending_outgoing(Some(2))
    };
    let connection_limits_b = connection_limits::Behaviour::new(conn_limits);

    Ok(LayeBehaviour {
        gossipsub: gossipsub_b,
        identify: identify_b,
        connection_limits: connection_limits_b,
    })
}

#[cfg(target_arch = "wasm32")]
fn build_swarm_with_transport(
    keypair: libp2p::identity::Keypair,
    behaviour: LayeBehaviour,
) -> Result<Begun, NetError> {
    let noise = libp2p::noise::Config::new(&keypair).map_err(|e| NetError::ProviderInternal {
        reason: format!("noise config from keypair: {e}"),
    })?;
    let swarm = SwarmBuilder::with_existing_identity(keypair)
        .with_wasm_bindgen()
        .with_other_transport(move |_key| {
            let ws = libp2p::websocket_websys::Transport::default()
                .upgrade(upgrade::Version::V1)
                .authenticate(noise)
                .multiplex(libp2p::yamux::Config::default())
                .map(|(p, m), _| (p, libp2p::core::muxing::StreamMuxerBox::new(m)));
            ws.boxed()
        })
        .map_err(|e| NetError::ProviderInternal {
            reason: format!("swarm transport: {e}"),
        })?
        .with_behaviour(|_key| behaviour)
        .map_err(|e| NetError::ProviderInternal {
            reason: format!("swarm behaviour: {e}"),
        })?
        .with_swarm_config(|c| c.with_idle_connection_timeout(Duration::from_secs(60)))
        .with_connection_timeout(Duration::from_secs(60))
        .build();
    Ok((swarm, None))
}

#[cfg(not(target_arch = "wasm32"))]
fn build_swarm_with_transport(
    keypair: libp2p::identity::Keypair,
    behaviour: LayeBehaviour,
) -> Result<Begun, NetError> {
    let noise = libp2p::noise::Config::new(&keypair).map_err(|e| NetError::ProviderInternal {
        reason: format!("noise config from keypair: {e}"),
    })?;
    // A peer of the cluster is dialed by the name its node has
    // (/dns4/k/tcp/4001/ws), so names are resolved beneath the socket.
    // A host that names no resolver (no /etc/resolv.conf, as in nix's build
    // sandbox) resolves with hickory's own, and its hosts file, rather than
    // not starting at all.
    let tcp = || libp2p::tcp::tokio::Transport::new(libp2p::tcp::Config::default());
    let (named, unnamed) = match libp2p::dns::tokio::Transport::system(tcp()) {
        Ok(named) => (named, None),
        Err(e) => {
            let own = libp2p::dns::tokio::Transport::custom(
                tcp(),
                libp2p::dns::ResolverConfig::default(),
                libp2p::dns::ResolverOpts::default(),
            );
            let reason = format!("this host names no resolver, and names are resolved with the built-in one: {e}");
            (own, Some(NetError::ProviderInternal { reason }))
        }
    };
    let swarm = SwarmBuilder::with_existing_identity(keypair)
        .with_tokio()
        .with_other_transport(move |_key| {
            libp2p::websocket::Config::new(named)
                .upgrade(upgrade::Version::V1)
                .authenticate(noise)
                .multiplex(libp2p::yamux::Config::default())
        })
        .map_err(|e| NetError::ProviderInternal {
            reason: format!("swarm transport: {e}"),
        })?
        .with_behaviour(|_key| behaviour)
        .map_err(|e| NetError::ProviderInternal {
            reason: format!("swarm behaviour: {e}"),
        })?
        .with_swarm_config(|c| c.with_idle_connection_timeout(Duration::from_secs(60)))
        .build();
    Ok((swarm, unnamed))
}

pub(crate) async fn drive_swarm(
    mut swarm: Swarm<LayeBehaviour>,
    mut cmd_rx: mpsc::UnboundedReceiver<Cmd>,
    events: Arc<Mutex<Vec<NetEvent>>>,
    bootstrap_addrs: Vec<String>,
    listen_addrs: Vec<String>,
    initial_topics: Vec<Topic>,
) {
    // The listeners still open. A peer that was asked to listen and holds
    // none is one nobody can reach, and says so once.
    let mut live: HashSet<ListenerId> = HashSet::new();
    let mut why_none = Vec::new();
    for addr_str in &listen_addrs {
        let listened = addr_str
            .parse::<libp2p::Multiaddr>()
            .map_err(|e| format!("parse multiaddr {addr_str}: {e}"))
            .and_then(|addr| {
                swarm
                    .listen_on(addr)
                    .map_err(|e| format!("listen on {addr_str}: {}", decode_error_chain(&e)))
            });
        match listened {
            Ok(id) => {
                live.insert(id);
            }
            Err(reason) => {
                why_none.push(reason.clone());
                push_event(&events, NetEvent::Error(NetError::NotListening { reason }));
            }
        }
    }
    if !listen_addrs.is_empty() && live.is_empty() {
        push_event(
            &events,
            NetEvent::Unreachable {
                reason: why_none.join("; "),
            },
        );
    }

    for topic in initial_topics {
        let t = gossipsub::IdentTopic::new(&topic.0);
        if let Err(e) = swarm.behaviour_mut().gossipsub.subscribe(&t) {
            push_event(
                &events,
                NetEvent::Error(NetError::SubscribeFailed {
                    topic,
                    reason: format!("{e}"),
                }),
            );
        }
    }

    // "before we have more ergonomic names, we should have the cluster be ready everywhere right?"
    //
    // A peer named by its id (/p2p/...) is one this peer stays connected to:
    // dialed again while it is away, so a peer that restarts is back in the
    // mesh without anyone dialing it by hand.
    let mut stay_with: Vec<(libp2p::Multiaddr, libp2p::PeerId)> = Vec::new();
    for addr_str in &bootstrap_addrs {
        match addr_str.parse::<libp2p::Multiaddr>() {
            Ok(addr) => {
                let peer = addr.iter().find_map(|p| match p {
                    libp2p::multiaddr::Protocol::P2p(peer) => Some(peer),
                    _ => None,
                });
                match peer {
                    Some(peer) => {
                        stay_with.push((addr, peer));
                    }
                    None => {
                        if let Err(e) = swarm.dial(addr) {
                            push_event(
                                &events,
                                NetEvent::Error(NetError::NotConnected {
                                    reason: format!("dial {addr_str}: {e}"),
                                }),
                            );
                        }
                    }
                }
            }
            Err(e) => {
                push_event(
                    &events,
                    NetEvent::Error(NetError::ProviderInternal {
                        reason: format!("parse multiaddr {addr_str}: {e}"),
                    }),
                );
            }
        }
    }
    let mut away: Vec<Away> = stay_with.iter().map(|_| Away::default()).collect();
    let mut tick: u64 = 0;
    redial(&mut swarm, &stay_with, &mut away, tick, &events);
    let mut again = futures_timer::Delay::new(REDIAL).fuse();

    loop {
        select_biased! {
            () = again => {
                tick += 1;
                redial(&mut swarm, &stay_with, &mut away, tick, &events);
                again = futures_timer::Delay::new(REDIAL).fuse();
            }
            cmd = cmd_rx.next() => {
                match cmd {
                    Some(Cmd::Publish { topic, bytes }) => {
                        let t = gossipsub::IdentTopic::new(&topic.0);
                        if let Err(e) = swarm.behaviour_mut().gossipsub.publish(t, bytes) {
                            push_event(&events, NetEvent::Error(NetError::PublishFailed {
                                topic,
                                reason: format!("{e}"),
                            }));
                        }
                    }
                    Some(Cmd::Subscribe(topic)) => {
                        let t = gossipsub::IdentTopic::new(&topic.0);
                        if let Err(e) = swarm.behaviour_mut().gossipsub.subscribe(&t) {
                            push_event(&events, NetEvent::Error(NetError::SubscribeFailed {
                                topic,
                                reason: format!("{e}"),
                            }));
                        }
                    }
                    Some(Cmd::Unsubscribe(topic)) => {
                        let t = gossipsub::IdentTopic::new(&topic.0);
                        swarm.behaviour_mut().gossipsub.unsubscribe(&t);
                    }
                    None => break,
                }
            }
            event = swarm.select_next_some() => {
                match event {
                    SwarmEvent::ListenerClosed { listener_id, addresses, reason } => {
                        let reason = match reason {
                            Ok(()) => format!("listener on {addresses:?} closed"),
                            Err(e) => format!("listener on {addresses:?} closed: {}", decode_error_chain(&e)),
                        };
                        push_event(&events, NetEvent::Error(NetError::NotListening { reason: reason.clone() }));
                        if live.remove(&listener_id) && live.is_empty() {
                            push_event(&events, NetEvent::Unreachable { reason });
                        }
                    }
                    SwarmEvent::ListenerError { error, .. } => {
                        push_event(&events, NetEvent::Error(NetError::NotListening {
                            reason: decode_error_chain(&error),
                        }));
                    }
                    other => handle_swarm_event(other, &events),
                }
            }
        }
    }
}

/// How long a peer this one stays with is away before it is dialed again.
const REDIAL: Duration = Duration::from_secs(10);

// "3. Redial backs off, and on a 429 waits as long as C says."
// "approved"
/// 「[Opus 5.5] The most REDIALs a peer that stays away waits between dials: 30 minutes.」
const MOST_REDIALS: u64 = 180;

/// 「[Opus 5.5] A peer this one stays with, while it is away: the REDIAL it is dialed again at,」
/// 「[Opus 5.5] and how many REDIALs the wait after that dial is, doubled at each dial.」
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Away {
    due: u64,
    wait: u64,
}

impl Away {
    /// 「[Opus 5.5] Whether the peer is dialed at this REDIAL; when it is, the next wait doubles.」
    pub(crate) fn dial_at(&mut self, tick: u64) -> bool {
        if tick < self.due {
            return false;
        }
        self.wait = (self.wait * 2).clamp(1, MOST_REDIALS);
        self.due = tick + self.wait;
        true
    }
}

/// Dials each peer this one stays with that it is neither connected to nor
/// 「[Opus 5.5] already dialing, once its wait is over. A peer it is connected to waits」
/// 「[Opus 5.5] nothing the next time it is away.」
fn redial(
    swarm: &mut Swarm<LayeBehaviour>,
    stay_with: &[(libp2p::Multiaddr, libp2p::PeerId)],
    away: &mut [Away],
    tick: u64,
    events: &Arc<Mutex<Vec<NetEvent>>>,
) {
    use libp2p::swarm::dial_opts::{DialOpts, PeerCondition};
    for ((addr, peer), away) in stay_with.iter().zip(away.iter_mut()) {
        if swarm.is_connected(peer) {
            *away = Away::default();
            continue;
        }
        if !away.dial_at(tick) {
            continue;
        }
        // From a port of its own: dialed from the port this peer listens on, a
        // peer that came back is the same pair of addresses as the connection
        // before it, which the host still holds closing, and the dial is refused
        // (os error 48) until it lets go, about 30 s on l.
        let dial = DialOpts::peer_id(*peer)
            .addresses(vec![addr.clone()])
            .condition(PeerCondition::DisconnectedAndNotDialing)
            .allocate_new_port()
            .build();
        match swarm.dial(dial) {
            Ok(()) | Err(libp2p::swarm::DialError::DialPeerConditionFalse(_)) => {}
            Err(e) => push_event(
                events,
                NetEvent::Error(NetError::NotConnected {
                    reason: format!("dial {addr}: {e}"),
                }),
            ),
        }
    }
}

fn push_event(events: &Arc<Mutex<Vec<NetEvent>>>, event: NetEvent) {
    events.lock().unwrap_or_else(|p| p.into_inner()).push(event);
}

fn handle_swarm_event(event: SwarmEvent<LayeBehaviourEvent>, events: &Arc<Mutex<Vec<NetEvent>>>) {
    match event {
        SwarmEvent::NewListenAddr { address, .. } => {
            push_event(
                events,
                NetEvent::Listening {
                    addr: address.to_string(),
                },
            );
        }
        SwarmEvent::ConnectionEstablished { peer_id, .. } => {
            push_event(
                events,
                NetEvent::PeerUp {
                    peer: PeerId(peer_id.to_string()),
                    addrs: Vec::new(),
                },
            );
        }
        SwarmEvent::ConnectionClosed { peer_id, cause, .. } => {
            push_event(
                events,
                NetEvent::PeerDown {
                    peer: PeerId(peer_id.to_string()),
                    reason: cause
                        .as_ref()
                        .map(|e| decode_error_chain(e))
                        .unwrap_or_else(|| "graceful close (no cause reported)".into()),
                },
            );
        }
        SwarmEvent::OutgoingConnectionError { peer_id, error, .. } => {
            let peer_str = peer_id
                .map(|p| p.to_string())
                .unwrap_or_else(|| "<unknown>".into());
            let chain = decode_error_chain(&error);
            push_event(
                events,
                NetEvent::Error(NetError::NotConnected {
                    reason: format!("outgoing dial to {peer_str}: {chain}"),
                }),
            );
        }
        SwarmEvent::IncomingConnectionError { error, .. } => {
            let chain = decode_error_chain(&error);
            push_event(
                events,
                NetEvent::Error(NetError::NotConnected {
                    reason: format!("incoming connection error: {chain}"),
                }),
            );
        }
        SwarmEvent::Behaviour(LayeBehaviourEvent::Gossipsub(gossipsub::Event::Message {
            propagation_source,
            message,
            ..
        })) => {
            // Signed source if present (the identity that signed the
            // payload), falling back to propagation_source. In a star
            // topology propagation is always the relay, so signed source
            // is what distinguishes peers.
            let from = message
                .source
                .as_ref()
                .map(|s| s.to_string())
                .unwrap_or_else(|| propagation_source.to_string());
            let from_did = message.source.as_ref().and_then(did_of);
            push_event(
                events,
                NetEvent::Message {
                    topic: Topic(message.topic.to_string()),
                    from: PeerId(from),
                    from_did,
                    bytes: message.data,
                    at_ms: now_ms(),
                },
            );
        }
        SwarmEvent::Behaviour(LayeBehaviourEvent::Gossipsub(gossipsub::Event::Subscribed {
            peer_id,
            topic,
        })) => {
            push_event(
                events,
                NetEvent::SubscriptionChange {
                    topic: Topic(topic.to_string()),
                    peer: PeerId(peer_id.to_string()),
                    joined: true,
                },
            );
        }
        SwarmEvent::Behaviour(LayeBehaviourEvent::Gossipsub(gossipsub::Event::Unsubscribed {
            peer_id,
            topic,
        })) => {
            push_event(
                events,
                NetEvent::SubscriptionChange {
                    topic: Topic(topic.to_string()),
                    peer: PeerId(peer_id.to_string()),
                    joined: false,
                },
            );
        }
        // 「[Opus 5.5] Identify / ConnectionLimits behaviour events are」
        // expected and uninteresting at the transport layer.
        _ => {}
    }
}

/// The did:key a peer id names. An ed25519 peer id carries its public key
/// inline (an identity multihash), so the key is read out of it, not looked up.
pub(crate) fn did_of(peer: &libp2p::PeerId) -> Option<String> {
    let multihash: &libp2p::multihash::Multihash<64> = peer.as_ref();
    if multihash.code() != 0 {
        return None;
    }
    // 「[Opus 5.6] The key as libp2p writes it in protobuf: type 1, ed25519, and its 32 bytes. Any other is none.」
    let key = multihash.digest().strip_prefix(&[8, 1, 18, 32])?;
    let key = key.first_chunk::<32>().filter(|_| key.len() == 32)?;
    Some(laye_me::didkey::encode(key))
}

/// Walks the error chain via `std::error::Error::source()`, extracting
/// `io::ErrorKind` at each level where the type downcasts to
/// `io::Error`. Stops `format!("{e:?}")`-style collapse — surfaces the
/// actual kinds instead of wrapped Custom errors. Bounded to 8 levels
/// so a pathological cycle can't spin.
fn decode_error_chain(err: &(dyn std::error::Error + 'static)) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(err);
    let mut depth = 0;
    while let Some(e) = current {
        if depth >= 8 {
            parts.push("…(chain truncated)".into());
            break;
        }
        if let Some(io_err) = e.downcast_ref::<std::io::Error>() {
            parts.push(format!("io::{:?}", io_err.kind()));
        } else {
            let s = format!("{e}");
            if !s.is_empty() {
                parts.push(s);
            }
        }
        current = e.source();
        depth += 1;
    }
    if parts.is_empty() {
        "(no detail)".into()
    } else {
        parts.join(" ← ")
    }
}

#[cfg(target_arch = "wasm32")]
fn now_ms() -> u64 {
    js_sys::Date::now() as u64
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::disallowed_methods, reason = "a clock set before 1970 is at 0")]
fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    // "3. Redial backs off, and on a 429 waits as long as C says."
    // "approved"
    /// 「[Opus 5.5] A peer that stays away is dialed at once, then after 1, 2, 4… REDIALs, never more」
    /// 「[Opus 5.5] than MOST_REDIALS apart; a peer that came back waits nothing the next time.」
    #[test]
    fn a_peer_that_stays_away_is_dialed_less_and_less() {
        let mut away = Away::default();
        let dialed: Vec<u64> = (0..64).filter(|tick| away.dial_at(*tick)).collect();
        assert_eq!(dialed, [0, 1, 3, 7, 15, 31, 63]);

        let mut away = Away::default();
        let mut last = 0;
        let mut gaps = Vec::new();
        for tick in 0..10_000 {
            if away.dial_at(tick) {
                gaps.push(tick - last);
                last = tick;
            }
        }
        assert_eq!(gaps.iter().max(), Some(&MOST_REDIALS));

        assert!(Away::default().dial_at(5), "a peer that came back is dialed at once");
    }

    /// 「[Opus 5.5] A day away is at most 56 dials of a peer, where it was 8,640.」
    #[test]
    fn a_day_away_is_at_most_fifty_six_dials() {
        let mut away = Away::default();
        let a_day = 24 * 60 * 60 / REDIAL.as_secs();
        let dials = (0..a_day).filter(|tick| away.dial_at(*tick)).count();
        assert!(dials <= 56, "{dials} dials in a day");
    }
}
