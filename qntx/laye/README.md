# 「[Fable 5.2] laye's Signum」

"a plugin exposes a signum, and that plugin is a connector to something,"
"you would expect it's signum to be the only real authority on what goes in there."

"i though we are going to start with almost nothing except for like"
"an identity sigil"

「[Fable 5.2] A QNTX plugin named `laye`: the last segment of this directory's URL is its name, and its Signum's ([ADR-002](https://github.com/teranos/QNTX/blob/main/docs/adr/ADR-002-plugin-configuration.md)). A node serves a signum as its own MCP ([ADR-038](https://github.com/teranos/QNTX/blob/main/docs/adr/ADR-038-MCP.md)), so what is here is what a person's Laye connector holds, and nothing else is.」

## 「[Fable 5.2] What it holds」

| Sigil | |
| --- | --- |
| `am` | 「[Fable 5.2] Who is asking, as the node laye stands in front of admitted them.」 |

"don't you think it's obvious why i start with the meatiest question ?"

「[Fable 5.2] `am` says what the node says of who asks and adds nothing: the account that signed in, the level, and the connector. It is where what a person's Claude is at laye gets settled, and that is not settled.」

## 「[Fable 5.2] Building」

    cargo test
    cargo build --release

「[Fable 5.2] A node takes it as the artifact `.github/workflows/signum.yml` uploads (`ci/signum.nix`).」
