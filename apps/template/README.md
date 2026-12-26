# My Pyr add-on

An add-on for [Pyr](https://pyr.gg), made with the Pyr app kit.

- `/hello Mara` in chat says hello.
- Its panel counts clicks and can wave in chat.

## Build

```
rustup target add wasm32-unknown-unknown     # once
cargo build --release --target wasm32-unknown-unknown
cargo test                                   # the unit tests, on your PC
```

Try it in Pyr: Library → Studio → Made one in Rust? → Try an add-on file, then pick
`target/wasm32-unknown-unknown/release/<name>.wasm`.

Making it with Claude? `CLAUDE.md` tells Claude how add-ons work.
