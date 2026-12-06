
# laye

## laye on your own machine

"nothing about ground or mycelia or laye or QNTX demands it to be custom compiled for their standard users"

laye-peer is released for Linux on x86_64 as one file, linked to nothing: no Nix, no Rust, nothing built on your machine.

```sh
curl -fsSL -o laye-peer https://github.com/Ground-Institute/laye/releases/latest/download/laye-peer-x86_64-linux
chmod +x laye-peer
./laye-peer --key ./laye-peer.key --listen /ip4/0.0.0.0/tcp/4001/ws
```

`--key` is your party's key: it is made at that path the first time, and kept there. laye-peer says who it is and where to dial it, one JSON line each on stdout, then every laye event. `--dial <multiaddr>` connects it to another peer; `https://c.sbvh.nl/health` says where to dial laye.ground.institute's.
