# ADR-0003 — Motor Rust único, WASM para web/mobile

**Data:** 2026-07-22 · **Status:** aceito

## Contexto
O princípio anti-retrabalho do Onze é "motor escrito uma vez, rodando em todo lugar". O plano v2.1 fazia isso com TS puro. O motor herdado do OFM é Rust (crates `engine`/`ofm_core`), hoje rodando só no Tauri desktop.

## Decisão
Manter o motor em Rust como fonte única de lógica:
- **Desktop:** nativo via Tauri (como hoje).
- **Web/PWA e Capacitor (mobile):** motor compilado para **WASM**, consumido pelo mesmo frontend React.
- **Servidor multiplayer:** mesmo crate, nativo.

## Consequências
- "Motor único" preservado; muda a linguagem, não o princípio.
- Custo: trabalhar em duas linguagens (Rust motor, TS UI); curva de aprendizado de Rust.
- Spike técnico obrigatório no início da Onda 4 (bindings WASM, tamanho do bundle, performance) antes de comprometer o cronograma.
- Simulação idêntica em todas as plataformas → multiplayer justo e replays, como no design.
