# Numen

God sim incremental en el navegador. Simulación en Rust (WASM), render en TypeScript + Canvas.

## Arrancar

    cd web
    pnpm install
    pnpm dev      # compila el WASM y levanta Vite

Tests de la simulación: `cd sim && cargo test --release`.

Requiere `wasm32-unknown-unknown` (`rustup target add wasm32-unknown-unknown`) y `wasm-bindgen-cli` 0.2.129.

## Estructura

- `sim/`: simulación (mundo procedural, entidades en structure-of-arrays).
- `web/`: Vite + TS, lee las posiciones directo de la memoria WASM.
