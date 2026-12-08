# laye

Distributed over different machines, networks, compute, providers and participants.

"i want laye to also be the A2A layer, collections get placed into and be added or removed from and be released."

- "it means the agents, interacting with them (the collections)"
- "so laye would not be owning llm gateway type stuff or other of that kind of automation"
- "hm... i guess QNTX hosts them, but isn't exclusive host, herder-core would be another one."

「[Opus 5.5, Fable 5.2] See [[QUOTES]], [[PLAN]] and [[RELEASED]]」

## 「[Opus 5.5] laye on your own machine」

"nothing about ground or mycelia or laye or QNTX demands it to be custom compiled for their standard users"

「[Opus 5.5] laye-peer is released for Linux on x86_64 as one file, linked to nothing: no Nix, no Rust, nothing built on your machine.」

```sh
「[Opus 5.5] curl -fsSL -o laye-peer https://github.com/Ground-Institute/laye/releases/latest/download/laye-peer-x86_64-linux」
「[Opus 5.5] chmod +x laye-peer」
「[Opus 5.5] ./laye-peer --key ./laye-peer.key --listen /ip4/0.0.0.0/tcp/4001/ws」
```

「[Opus 5.5] `--key` is your party's key: it is made at that path the first time, and kept there. laye-peer says who it is and where to dial it, one JSON line each on stdout, then every laye event. `--dial <multiaddr>` connects it to another peer; `https://c.sbvh.nl/health` says where to dial laye.ground.institute's.」
