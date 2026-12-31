# Scopulus

A homelab documentation project.

Scopulus lets home lab owners model their infrastructure, see it on a
whiteboard, and check what can reach what.

It is at the very beginning. The server starts and says that it is running,
and that is all it does so far.

- `model` defines what a home lab consists of and checks that a lab makes sense.
- `server` is the program that you run. It does not use the model yet.

## Run it

You need [Rust](https://rustup.rs). The right version is installed
automatically.

```sh
cargo run
curl http://127.0.0.1:8080/api/health
```

The server accepts connections only from your own machine. To change that, set
the address:

```sh
SCOPULUS_LISTEN=0.0.0.0:8080 cargo run
```

There is no sign-in and no encryption yet, so do this only for testing.

## Check your changes

```sh
cargo fmt --check
cargo clippy --all-targets
cargo test
cargo deny check   # needs: cargo install cargo-deny --locked
```

The same checks run on every pull request.

## Licence

GNU General Public License, version 3. See [LICENSE](LICENSE).
