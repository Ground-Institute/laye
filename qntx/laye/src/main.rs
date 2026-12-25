// 「[Fable 5.2] tonic's Status is the error of every call a node makes of a plugin.」
#![allow(clippy::result_large_err)]

use std::net::SocketAddr;

use qntx_grpc::plugin::proto::domain_plugin_service_server::DomainPluginServiceServer;
use qntx_grpc::plugin::shutdown_signal;
use tokio::net::TcpListener;
use tokio_stream::wrappers::TcpListenerStream;
use tonic::transport::Server;
use tracing::{info, warn};

mod service;

/// 「[Fable 5.2] What a node asks a build for its version by, and what it answers under.」
const BINARY: &str = "qntx-laye-plugin";

/// 「[Fable 5.2] How many ports past the one asked for are tried when it is taken.」
const PORTS_TRIED: u16 = 10;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut port: u16 = 9060;
    let mut said = std::env::args().skip(1);
    while let Some(arg) = said.next() {
        match arg.as_str() {
            "--version" => {
                println!("{BINARY} {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--port" => {
                let given = said.next().ok_or("--port names no port")?;
                port = given
                    .parse()
                    .map_err(|e| format!("--port {given} is not a port: {e}"))?;
            }
            other => return Err(format!("{BINARY} does not take {other}").into()),
        }
    }

    tracing_subscriber::fmt()
        .without_time()
        .with_target(false)
        .init();

    let listener = bound(port).await?;
    let at = listener.local_addr()?;
    info!(version = env!("CARGO_PKG_VERSION"), %at, "laye's Signum listens");
    // 「[Fable 5.2] The node reads the port off this line.」
    println!("QNTX_PLUGIN_PORT={}", at.port());

    Server::builder()
        .add_service(DomainPluginServiceServer::new(service::Laye::default()))
        .serve_with_incoming_shutdown(TcpListenerStream::new(listener), shutdown_signal())
        .await?;
    Ok(())
}

/// 「[Fable 5.2] The port asked for, or the next one free: two plugins starting at once can be handed the same one.」
async fn bound(asked: u16) -> Result<TcpListener, Box<dyn std::error::Error>> {
    let mut port = asked;
    for _ in 0..PORTS_TRIED {
        match TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port))).await {
            Ok(listener) => return Ok(listener),
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
                warn!(port, "the port is taken, and the next is tried");
                port = port
                    .checked_add(1)
                    .ok_or("no port is left past the one asked for")?;
            }
            Err(e) => return Err(e.into()),
        }
    }
    Err(format!("none of the {PORTS_TRIED} ports from {asked} is free").into())
}
