# ADR-0001 — Fork do OpenFootManager como base do Projeto Onze

**Data:** 2026-07-22 · **Status:** aceito

## Contexto
O plano v2.1 previa construir tudo do zero (motor TS, monorepo pnpm, ~7 fases). O OpenFootManager (github.com/openfootmanager/openfootmanager) já entrega motor de partida testado (69 testes), loop de temporada, treino, finanças, transferências, scouting, saves, i18n e UI — na mesma stack de frontend que o Onze havia travado (React+TS+Zustand+i18next+Tauri). Os dois fundamentos inegociáveis do Onze (RNG semeado e event log) já existem no motor.

## Decisão
Fork do OFM. Todo o esforço vai para o delta (Ondas 0–6 do PLANO v3.0): identidade Brasfoot, intangíveis, imprensa, lendas, plataformas web/mobile, multiplayer, sandbox/editor.

## Consequências
- Ganho estimado de ~1 ano de trabalho; jogo jogável desde o dia 1.
- Herda GPL-3 (ADR-0002) e motor em Rust (ADR-0003).
- Upstream mantido como remote para cherry-pick de correções.
- Alternativa rejeitada: usar OFM só como referência e reescrever motor em TS — descartada por custo/tempo sem ganho proporcional.
