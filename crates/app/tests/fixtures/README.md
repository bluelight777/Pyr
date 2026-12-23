# Test fixtures

- `dice.wasm`: the Dice add-on (`apps/dice`), built to WebAssembly with
  `cargo build --release --target wasm32-unknown-unknown -p pyr-dice` in `apps/`. The add-on
  sandbox tests (`src/plugins/addon.rs`) run it. Rebuild it when the kit's protocol changes.
