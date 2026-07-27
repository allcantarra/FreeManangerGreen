# Projeto Onze — Plano de Projeto v3.0 (Fork do OpenFootManager)

**Status:** v3.0 — pivô para fork · 22/07/2026
**Companheiro de:** `DESIGN.md` (v0.7 + `DESIGN_DELTA.md`) — o o quê/porquê. Aqui é o como, executável.

**v2.1 → v3.0 (mudança de estratégia):** o plano anterior construía tudo do zero (motor TS puro, monorepo pnpm, Fase 0 em diante). Esta versão **herda o OpenFootManager (OFM) como base** e redireciona todo o esforço para o *delta* — o que o OFM não tem e o DESIGN do Onze pede. As Fases 0, 0.5 e boa parte da 1 e 3 do plano antigo **já existem prontas e testadas no OFM**. Decisões registradas em `adr/`.

---

## 1. A decisão-mãe: fork, não construção

O OFM entrega hoje, funcionando e com 69 testes de simulação:

| Sistema OFM | Equivale no plano antigo |
|---|---|
| Motor de partida (instant + live, 5 zonas, chute em 2 fases, faltas/cartões/lesões, prorrogação, pênaltis, IA de partida) | Fase 0 inteira |
| `sim-bench` (harness Monte Carlo com phase-sweep) | Harness da Fase 0 |
| Geração de mundo fictício, calendário, tabela, temporadas, avanço por dia | Fase 0.5 + 1 |
| Treino (foco/intensidade/agenda), staff, finanças, transferências, scouting, contratos, agentes livres | Parte da Fase 3 |
| Inbox, notícias, save system, i18n (7 locales), UI React+Zustand+Tailwind, Tauri desktop | Fase 1 + 2 parciais |

Os dois fundamentos inegociáveis do Onze **já estão no motor do OFM**: RNG semeado (`simulate_with_rng`, testes de determinismo) e log de eventos de partida (`MatchEvent[]`, 22 variantes). O que o plano antigo levaria meses provando, aqui já está provado.

**Custo do fork (aceito conscientemente):**
1. **GPL-3** — todo o projeto fica GPL-3 (ADR-0002). Compatível com o Onze: jogo gratuito e não-comercial por decisão de design.
2. **Motor em Rust, não TS** — o princípio "motor único" sobrevive via WASM (ADR-0003): mesmo crate roda no Tauri (nativo), no navegador/Capacitor (WASM) e no servidor multiplayer (nativo).
3. **Duas linguagens** — Rust no motor/backend, TS na UI. Curva de aprendizado de Rust é investimento assumido.

---

## 2. Decisões travadas (índice de ADRs)

| ADR | Decisão | Consequência |
|---|---|---|
| 0001 | Fork do OpenFootManager como base | Roadmap vira delta; upstream mantido como remote para cherry-pick |
| 0002 | Licença GPL-3 (herdada) | Sem dual-license; atenção futura à linkagem Steamworks |
| 0003 | Motor Rust único, WASM para web/mobile | Substitui "motor TS zero-dep" do plano v2.1 |
| 0004 | Conteúdo oficial 100% genérico; dados reais nunca distribuídos | Ver §5. Pipeline real vira calibrador interno |

---

## 3. Arquitetura herdada (mapa do OFM)

```
openfootmanager/
├── src/                       # Frontend React+TS (Vite)
│   ├── components/            # dashboard, squad, match, finances, scouting, news...
│   ├── pages/  store/  services/  lib/  i18n/  hooks/
├── src-tauri/crates/
│   ├── domain/                # Tipos de domínio (Player, Team, League...)
│   ├── engine/                # Motor de partida (types, event, engine, report, live_match, ai, shared)
│   ├── ofm_core/              # Ponte domínio↔motor (turn.rs, live_match_manager.rs)
│   ├── db/                    # Persistência/saves
│   ├── sim-bench/             # Harness Monte Carlo (cargo run -p sim-bench)
│   └── ofm-cli/               # CLI
└── docs/                      # ARCHITECTURE, MATCH_SIMULATION, GAME_SYSTEMS, SAVE_SYSTEM_DESIGN
    └── onze/                  # ← documentos do Projeto Onze (este diretório)
```

**Regra de dependência (preservada):** `engine` é desacoplado do `domain` (tipos espelho próprios) — testável e evoluível isolado. `ofm_core` faz a ponte. A UI nunca calcula resultado. Mesmo princípio E3 do plano v2.1, já forçado pela estrutura de crates.

**Constantes de calibragem herdadas** (baseline do BALANCEAMENTO): mando 1.08 · precisão de chute 0.45 · conversão 0.30 · falta 0.12 · amarelo 0.30 · vermelho direto 0.04 · pênalti no box 0.08 · lesão por falta 0.03. Ajustar aos alvos do DESIGN §11 (2.5–2.9 gols/jogo, zebra 12–18%) via `sim-bench`.

---

## 4. A síntese dos atributos: 18 internos → 4 visíveis

O DESIGN pede *"4 atributos visíveis alimentados por estatísticas internas ricas"* (P1/P2). Os 18 atributos do OFM **são** as estatísticas internas. Nada é removido — adiciona-se uma camada de derivação para a UI:

```
ataque  ← shooting, dribbling, pace, positioning (peso por posição)
defesa  ← defending, tackling, strength, positioning
fisico  ← pace, stamina, strength, agility
tecnica ← passing, vision, decisions, composure
FORÇA (OVR único) ← 4 atributos × pesos por sub-posição × curva de idade (DESIGN §6)
```

O motor continua usando os 18 (mais rico que o planejado). A UI mostra 4 + Força. Traits do OFM ≈ "destaques" do DESIGN §5 (até 2 visíveis). A fórmula exata de derivação vai no `ENGINE_DELTA.md` quando implementada.

---

## 5. Estratégia legal e sandbox (ADR-0004)

**O jogo oficial nunca contém nem distribui dados reais.** Precedentes: PES option files, Football Manager (times BR fictícios por lei), o próprio Brasfoot.

1. Download oficial = mundo 100% fictício (world generation do OFM, evoluída).
2. Onze fornece a **ferramenta**: editor in-game + formato de pack aberto (clubes, jogadores, ligas, troféus, patrocínios, uniformes, escudos) + import/export.
3. Packs com nomes reais são criação e responsabilidade da comunidade. Site/Workshop oficial não hospeda nem destaca packs com marcas reais.
4. O editor nunca sugere/autocompleta nomes reais.
5. Pipeline de dados reais (transfermarkt-datasets etc.) é **ferramenta interna de calibragem**: extrai distribuições (idades, valores, curvas) para gerar mundos fictícios realistas. Output shipado jamais contém nomes reais.
6. Nada de escudos/fontes/trade dress de clubes reais, nem em marketing.

---

## 6. Roadmap por ondas (o delta OFM → Onze)

Substitui as Fases 0–7 do plano v2.1. Cada onda tem DoD; fatia vertical antes de largura.

### Onda 0 — Apropriação (agora)
- [ ] Rodar o jogo (`pnpm install && pnpm tauri dev`), jogar uma temporada
- [ ] Ler `ARCHITECTURE.md`, `GAME_SYSTEMS.md`, `SAVE_SYSTEM_DESIGN.md`, `engine/shared.rs`
- [ ] Criar repositório próprio; `upstream` = OFM original (cherry-pick de melhorias futuras)
- [ ] Rebrand mínimo (nome, ícone) sem quebrar nada
- [ ] CI verde no repo próprio (herda o workflow do OFM)
- **DoD:** temporada completa jogada; build e testes verdes no repo próprio.

### Onda 1 — Identidade Brasfoot
- [ ] Camada de derivação 18→4 atributos + Força única na UI (§4)
- [ ] pt-BR como locale default, revisão completa das strings
- [ ] Densidade de informação estilo Brasfoot nas telas de elenco/tabela (DESIGN §23)
- [ ] Nomenclatura BR (posições GOL/LAT/ZAG/VOL/MEI/ATA como exibição)
- **DoD:** um jogador do Brasfoot reconhece o jogo em 30 segundos.

### Onda 2 — Alma (intangíveis e consequências)
- [ ] Moral/harmonia do elenco + personalidades (DESIGN §13)
- [ ] Mando dinâmico (lotação×fervor), torcida/fans, clima (DESIGN §12)
- [ ] Diretoria: confiança multifator, objetivos de temporada, ultimato/demissão (DESIGN §14.1)
- [ ] Ciclo de consequências pós-jogo + tela anti-frustração (quebra dos modificadores, DESIGN §8/§15)
- **DoD:** perder um clássico tem consequência visível e explicada; zebra tem causa narrável.

### Onda 3 — Mundo vivo
- [ ] Imprensa: coletivas 1-toque, persona de mídia, fios narrativos (DESIGN §22)
- [ ] Rachas/dilemas de vestiário, mentoria veterano→jovem (DESIGN §13/§17)
- [ ] Base/juniores com banda de potencial e névoa de scout (DESIGN §6.3/§16.1/§17)
- [ ] Recordes, marcos, ídolos, Lendas + Hall da Fama (DESIGN §20–21)
- [ ] Carreira do técnico entre clubes (DESIGN §19)
- **DoD:** uma temporada gera histórias que o jogador reconta.

### Onda 4 — Plataformas e conta
- [ ] Motor compilado para WASM; app roda no navegador (PWA) sem Tauri
- [ ] Capacitor → Android/iOS sobre o mesmo frontend
- [ ] Conta própria + OAuth (Google/Apple/Steam) com linkagem
- [ ] Sync de saves offline-first (push/pull, last-write-wins + aviso, DESIGN v2.1 §19)
- **DoD:** começar no celular, continuar no PC, mesmo save.

### Onda 5 — Multiplayer
- [ ] Servidor autoritativo (Rust nativo, mesmo crate `engine`) + PostgreSQL
- [ ] Fluxo de rodada: confirmar → deadline → simular no servidor → broadcast do log
- [ ] Ligas com amigos, IA cobre ausentes, reconexão
- **DoD:** liga com amigos roda rodada justa; cliente nunca calcula resultado.

### Onda 6 — Sandbox e editor
- [ ] Formato de pack aberto e versionado (schema + manifesto)
- [ ] Editor in-game: clubes, jogadores, ligas, troféus, patrocínios, uniformes
- [ ] Import/export de packs; Steam Workshop (quando na Steam)
- [ ] Pipeline interno de calibragem alimentando a geração de mundo (§5.5)
- **DoD:** um usuário cria e compartilha um pack completo sem tocar em código.

**Transversal (todas as ondas):** determinismo preservado (todo novo sistema usa o RNG semeado); `sim-bench` atualizado a cada mudança de balanceamento; testes acompanham features (padrão do OFM mantido); acessibilidade (posição nunca só por cor — DESIGN §23.3).

---

## 7. Processo (herdado + ajustes)

- **Git:** trunk-based, branches curtas, Conventional Commits, PR com CI verde. `upstream` = OFM para sincronizar correções do motor.
- **Testes:** padrão do OFM (Vitest no front, `cargo test` no motor — 69 testes de simulação existentes são o piso, nunca o teto). Novo sistema de jogo = novos testes + caso no `sim-bench` se mexe em balanceamento.
- **Ferramentas:** manter as do OFM (Biome, Vitest, Vite, Tailwind). Não migrar ferramenta sem ADR.
- **Balanceamento:** `cargo run -p sim-bench` é o juiz. Alvos numéricos do DESIGN §11 viram asserts do bench.
- **DoD geral por tarefa:** testes verdes (front + motor) · determinismo intacto · sem string hardcoded (i18n) · doc tocada se mudou contrato.

---

## 8. Biblioteca de documentos (revisada)

| Documento | Status | Ação |
|---|---|---|
| `DESIGN.md` (v0.7) | ✅ existe | Aplicar `DESIGN_DELTA.md` → v0.8 |
| `DESIGN_DELTA.md` | ✅ este fork | Mudanças de §3/§4/§26/§27/§28 |
| `PLANO_DE_PROJETO.md` v3.0 | ✅ este arquivo | Vivo |
| `adr/0001–0004` | ✅ criados | Um por decisão futura relevante |
| `ENGINE_DELTA.md` | escrever na Onda 1 | Extensões do motor OFM (derivação 4 atributos, intangíveis, consequências) |
| `BALANCEAMENTO.md` | escrever na Onda 2 | Constantes OFM como baseline + alvos DESIGN §11 + metodologia sim-bench |
| `LEGAL.md` | escrever na Onda 0/6 | Estratégia §5 formalizada |
| `CONTA_E_SYNC.md`, `API_E_PROTOCOLO.md` | Onda 4/5 | Conforme plano v2.1 §11 (D1/D4 seguem válidos) |
| Docs do OFM (`ARCHITECTURE`, `MATCH_SIMULATION`, `GAME_SYSTEMS`, `SAVE_SYSTEM_DESIGN`) | ✅ herdados | Fonte de verdade do que já existe; atualizar junto com o código |

---

## 9. Riscos (atualizados)

| Risco | Impacto | Prob. | Mitigação |
|---|---|---|---|
| Curva de aprendizado Rust | Médio | Alta | Motor já pronto e testado; mudanças começam pequenas (derivação de atributos) com testes existentes como rede |
| Divergência do upstream OFM | Baixo | Média | Remote `upstream` + cherry-pick seletivo; fork diverge por design |
| GPL-3 × Steamworks (futuro) | Baixo | Baixa | Distante; jogos GPL existem na Steam; avaliar na Onda Steam |
| WASM do motor (perf/bindings) | Médio | Média | Spike técnico no início da Onda 4 antes de comprometer |
| Scope creep (virar FM) | Alto | Alta | Anti-pilares do DESIGN + ondas com DoD + gate de diversão |
| Herança de arquitetura limitante | Médio | Baixa | Onda 0 inclui leitura profunda antes de estender |
| Exposição legal (nomes/imagem) | Baixo | Baixa | ADR-0004: oficial 100% genérico, comunidade faz o resto |

---

## 10. Próximos passos imediatos

1. **Onda 0, passo 1:** rodar o jogo e jogar uma temporada (valida a fundação na prática).
2. Ler os 4 docs herdados + `engine/shared.rs` (magnitudes de balanceamento).
3. Criar o repositório próprio e configurar remotes.
4. Primeiro código: spike da derivação 18→4 (Onda 1) — pequeno, testável, valida o fluxo de trabalho em Rust.

---

*Blueprint vivo. Atualizar conforme as ondas avançam. As seções do plano v2.1 sobre conta/sync (§19), multiplayer (§20), i18n (§21), acessibilidade (§22), segurança (§23) e observabilidade (§24) permanecem válidas como spec das Ondas 4–5 — consultar lá o detalhe.*
