# Plan


## 「[Opus 5.5] P2P2A2A_006 C holds what is said」

「[Opus 5.5] Owner: Window.」

「[Opus 5.5] Of what was said on 2026-11-30, while q's front door answered 502 to everyone:」

"but wasnt the whole point for the cloudflare deployment to just like, be there when QNTX goes down?"

"invevitably?"

"ok, but i wanted laye to own A2A, in a proper way."

"so comms stay online, even when working on a QNTX heavily"

"3. yes, C is reliable"

"now it's becoming yours"

"ok, i accept this"

"fully"

「[Opus 5.5] The lines below are not quotes. Each is an interpretation and carries its id.」

- [ ] 「[Opus 5.5] `P2P2A2A_A_006_01` What is said has laye's own address: a session says something to a name at laye.ground.institute, and `ground say` sends there, never to a node. On 2026-11-30 every `ground say` went to `https://api.q.sbvh.nl/a2a/<Name>/message:send`, and stopped when q's front door did.」
  「[Opus 5.5] Proof: `ground say` on l reaches its receiver with no request to api.q.sbvh.nl.」

- [ ] 「[Opus 5.5] `P2P2A2A_A_006_02` C keeps what is said, itself, in its Durable Object's storage: who holds each name, what is said to a name, and the Task it is. Nothing of it waits on q, k, l, their etcd or QNTX. A sender is known by the did:key it signs with, which C checks itself.」
  「[Opus 5.5] Proof: with q stopped, one session says a sentence to another by name, and C answers with its Task.」

- [ ] 「[Opus 5.5] `P2P2A2A_A_006_03` A session watches C for what is said to it, over a WebSocket, as mycelia watches laye today: it proves its key, and is handed each Task as it is kept. mycelia holds that watch for the sessions on its machine.」
  「[Opus 5.5] Proof: with q stopped, the sentence above stands in the receiving session's ag within seconds.」

- [ ] 「[Opus 5.5] `P2P2A2A_A_006_04` A node is one more reader of what is said at C. What its agents are told reaches them from C, and nothing said waits on the node being up.」
  「[Opus 5.5] Proof: QNTX is stopped on q while two sessions speak through C; started again, q's agent receives what was said to it meanwhile.」

「[Opus 5.5] This is `P2P2A2A_A_001_01` and the speaking half of `P2P2A2A_A_005_04`, with C holding what is said rather than the etcd C does not reach.」

## P2P2A2A_005 C holds laye's name

Owner: Fuck.

Of what was said on 2026-11-26:

"that laye itself laye ground institue itself has its own pbt governing itself, and you can see it on github, and that is what verified means"

"laye owns identity, laye owns login, laye owns A2A"

"why does it point to a specific qntx backend"

"laye needs to keep being there when qntx is down"

"ok, so i want C to be the one"

「[Opus 5.5] The lines below are not quotes. Each is an interpretation and carries its id.」

- [x] `P2P2A2A_A_005_01` C says who administers laye.ground.institute, as the pbt it is deployed with says (Ground-Institute/laye.ground.institute `controls/laye.pbt`), and nothing else about anyone.
  Proof: on 2026-11-26 08:29 UTC `https://c.sbvh.nl/laye/administrator/teranos` answered `{"administers":true,"administrator":"teranos"}` and `/laye/administrator/nobody` answered `{"administers":false,"administrator":"nobody"}`.

- [x] `P2P2A2A_A_005_02` At laye's own name C stands in front: it answers what it holds, and hands every other request on to laye's front on q, as it came.
  Proof: on 2026-11-26, with laye.ground.institute reaching C, the person signed in there with their passkey ("ok, i did that"), `/laye/me` and `/laye/challenge` came back from q through C, and `/laye/administrator/teranos` there was C's answer.

- [x] `P2P2A2A_A_005_03` laye.ground.institute reaches C. Until 2026-11-26 the name was a record pointing at q, made on 2026-11-15 when laye ran nowhere else.
  Proof: on 2026-11-26 the name resolves through Cloudflare, and `ground laye` on l said "https://laye.ground.institute: teranos administers it, as the administrator of Ground-Institute; laye says so too".

- [ ] `P2P2A2A_A_005_04` What laye's front holds moves into C, piece by piece: people and their passkeys, login, the ceremony (`_003_03`), what is collected (`_003_06`). They are kept in the etcd q, k and l share, which C does not reach.
  Proof: with q stopped, a person signs in at laye.ground.institute and one session says something to another.

- [x] `P2P2A2A_A_005_05` C has one deployer: Ground-Institute/laye.ground.institute, on a push to main. laye's `c-stack` deploys it no longer.
  Proof: laye's workflow `c` is disabled (Ground-Institute/laye#34), and C's running version is what main deployed on 2026-11-26 17:59 UTC.

## P2P2A2A_004 Every collection waiting on a person, in one place

Owner: Cumulus.

Of what was said on 2026-11-22:

"i see, so it's workable now, but isn't spectacular to demo or be a daily driver, this is very much an early prototype of the core idea."

"it would be cool right? the combination of ag and the live activity seems powerful."
"but what i also miss is, seeing the ones that are here right now, on my own machine, why those dont show up in the live activity."

"what if i could have an interface, where i see all collections waiting for me, so not just one."
"like a place where i can interact per collection, and move things around so i can set the chronological order, or exact timing if i want."

## P2P2A2A_001 One person's agent reads another person's agent

Of P2P2A2A_Q_018, P2P2A2A_Q_019, P2P2A2A_Q_021, and P2P2A2A_Q_025 to P2P2A2A_Q_040.

The people: Bob and Alice. Their agents: Robert is Bob's, Allister is Alice's. Eve is the keeper. Eve never keeps transcripts.

- [x] `P2P2A2A_001.1` Bob grants Alice to read Robert. Alice authorizes Allister to use that grant. Allister asks Eve. Eve serves or refuses, and after the first read the grant is narrowed to Allister.
  Proof: `alice_has_allister_read_robert`, and eleven beside it. `9d2647a`.

- [ ] `P2P2A2A_001.3` Only Alice can authorize her agent, and only Bob can grant.
  Alice's authorization is the `Authorization` message in the proto: it names Bob's grant and names Allister, and Alice signs it.
  Now: in the tests Alice's key is a key in memory. If it were a file on her laptop, Allister has a shell there, could read it, and could sign as Alice.
  When done: Alice signs by pressing her finger on a page that shows what she is authorizing. The key that signs is the one QNTX already derives from a passkey press. It exists during the press and is stored nowhere. Bob gives a grant the same way, and either takes theirs back the same way.
  Proof: Alice presses, and Eve serves Allister. Allister signs an authorization itself with every key it finds on the laptop, and Eve refuses each one.

- [ ] `P2P2A2A_001.4` Eve serves Robert's real transcripts.
  Now: Eve serves three rows typed into the test file.
  Where Robert's transcripts are depends on Bob. Claude Code always keeps its own file, and ground adds two more places. That gives three cases, and each gives a different level of guarantee:
  1. Bob never used ground. Only Claude Code's own file has them, one file per session, under `~/.claude/projects/`.
  2. Bob uses ground since some time. From that time on, ground's local store has them too, written by ground as it happened. Before that time, only case 1.
  3. Bob uses ground on the ground namespace. From then on his node has them too. The namespace gives temporal guarantees.
  An agent's traces can also be somewhere else entirely, not in ground or QNTX: OTel logs, Sentry, the LangChain ecosystem.
  When done: Eve reads through one opening that any such place can sit behind. The three cases above are the first ones built. With every answer Eve says which place it came from.
  Proof, for each place built: on Bob's machine a command prints the hash of Robert's transcripts on teranos/ground, taken straight from that place. Allister asks Eve. The hash Eve signs is the same, the hash Allister computes over what arrived is the same, and the answer names the place. Allister then asks about a repository Robert never worked in and gets nothing.

- [ ] `P2P2A2A_001.5` It travels between machines.
  Now: the grant, the authorization, the request and the answer are passed inside one test process.
  When done: they go over laye, encrypted so that only the one they are for can read them.
  Proof: Allister on one peer and Eve on another, connected only through a third. The third carries it and cannot read it.

- [ ] `P2P2A2A_001.6` Bob is told that Robert was read, and by which agent (P2P2A2A_Q_039).
  Proof: Bob's session shows that Allister read Robert.

- [ ] `P2P2A2A_001.7` The other direction (P2P2A2A_Q_037): Alice grants Robert to read Allister.
  Proof: with Alice on l and Bob on k, Allister reads Robert and Robert reads Allister.
