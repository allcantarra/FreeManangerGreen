# DESIGN_DELTA — v0.7 → v0.8

Mudanças no `DESIGN.md` decorrentes do fork do OpenFootManager (ADR-0001..0004). A visão, pilares e sistemas de jogo (§1–§25) permanecem — muda o *como* e a postura legal.

## §3 Arquitetura
- Motor: **Rust** (crate `engine` do OFM), não TS puro. Motor único preservado via WASM: nativo no Tauri e servidor, WASM no navegador/Capacitor.
- RNG semeado e event sourcing: **já existentes** no motor herdado (`simulate_with_rng`, `MatchEvent[]`). Requisito atendido, não a construir.
- Regra de dependência: forçada pela estrutura de crates (`engine` desacoplado de `domain`; `ofm_core` faz a ponte).

## §5–§6 Modelo de dados / fórmula do jogador
- Internamente o jogador tem os **18 atributos do OFM** (as "estatísticas internas ricas" que o design já previa). Os 4 atributos visíveis (ataque/defesa/físico/técnica) e a Força única são **derivados** dos 18 para a UI. Traits do OFM ≈ destaques.

## §4 + §27 Dados reais / legal (mudança de postura)
- **Antes:** pack genérico default + pack real opcional distribuído pelo projeto.
- **Agora (ADR-0004):** o oficial é **sempre e somente genérico** (world generation). O projeto nunca distribui, hospeda ou destaca dados reais. Fornece o editor + formato de pack aberto; packs com nomes reais são criação e responsabilidade da comunidade (precedente: PES option files, FM, Brasfoot).
- Pipeline de dados reais rebaixado a **calibrador interno**: extrai distribuições estatísticas para gerar mundos fictícios realistas; nomes reais nunca saem dele para o produto.

## §26 Stack
- Herdada do OFM: React 19 + TS + Vite + Tailwind + Zustand + i18next (7 locales) + Tauri v2 + Rust (crates domain/engine/ofm_core/db/sim-bench). Biome no lugar de ESLint/Prettier.
- Licença: **GPL-3** (herdada), substitui a ideia de motor MIT.

## §28 Roadmap
- Fases 0–7 substituídas pelas **Ondas 0–6** do `PLANO_DE_PROJETO.md` v3.0 §6. Fase 0/0.5 e partes da 1/3: já entregues pelo OFM.
- Harness de calibragem: `sim-bench` (existente). Alvos do §11 viram asserts do bench.
