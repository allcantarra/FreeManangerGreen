# Copa América e Eurocopa

Status: aprovado, aguardando plano de implementação.

## Contexto

A Fase 5 (`2026-07-25-selecao-nacional.md`) já deixou seleção nacional
jogável: convite de federação, convocação de elenco, partida ao vivo/
espectador/instantânea, calendário de janelas internacionais reconciliado
com o de clube. A Copa do Mundo (`world_cup.rs`) já é 100% real e funcional:
eliminatórias por confederação (16 UEFA / 9 CAF / 8 AFC / 6 CONMEBOL / 6
CONCACAF / 1 OFC / 2 repescagem intercontinental = 48 vagas), sorteio, fase
de grupos, mata-mata, final, registro de campeão em `world_history`.

Faltam as duas maiores copas continentais: Eurocopa (UEFA) e Copa América
(CONMEBOL). Este spec cobre as duas juntas, mas reaproveitando um módulo
comum em vez de duplicar `world_cup.rs`.

Infra já existente e reaproveitável, confirmada por exploração de código:
- `group_stage.rs::generate_group_knockout_cup_with[_groups]` +
  `GroupStageConfig` — motor genérico de grupos + mata-mata, já usado por
  `world_cup.rs` e `club_world_cup.rs`. Suporta `qualifiers_per_group`,
  `best_third_qualifiers` (a regra dos "melhores terceiros"),
  `knockout_round_gap_days`, tudo parametrizável.
- `NationalTeam.region_id` + `nations::confederation_of_region` — já
  classificam toda seleção por confederação (UEFA/CONMEBOL/CAF/AFC/
  CONCACAF/OFC).
- Janelas internacionais fixas (5 por temporada) +
  `schedule::shift_fixtures_off_reserved_dates` — já bloqueiam essas datas
  do calendário de clube antes mesmo dos jogos de clube serem gerados. Não
  precisa de mecanismo novo de calendário.
- `WorldHistoryArchive.world_cup_champions`/`world_cup_hosts` — modelo a
  espelhar para os registros de campeão de cada nova copa.

## Objetivo

Manager pode disputar Eurocopa e/ou Copa América com a seleção sob seu
comando (as mesmas telas de convocação/partida da Fase 5), incluindo a fase
eliminatória real de cada torneio. Todas as demais seleções continuam
auto-simuladas, sem mudança de comportamento — mesmo princípio de isolamento
já usado na Copa do Mundo e na Fase 5.

## Design

### 1. Módulo genérico `continental_cup.rs` (novo)

Em vez de duas cópias de `world_cup.rs` (2792 linhas, boa parte dela
complexidade específica das 6 confederações da Copa do Mundo), um módulo
novo e menor parametrizado por:

```rust
struct ContinentalCupConfig {
    competition_name: &'static str,      // "Eurocopa" / "Copa América"
    confederation: Confederation,         // Uefa / Conmebol
    finalist_count: usize,                // 24 / 16
    qualifying: QualifyingMode,           // Full (eliminatória própria) / DirectEntry
    guest_confederation: Option<Confederation>, // None / Some(Concacaf)
    guest_count: usize,                   // 0 / 6
    group_stage: GroupStageConfig,        // best_third_qualifiers=4 p/ Euro, 0 p/ CopaAmérica
}
```

Funções principais (espelhando o fluxo de `world_cup.rs`, mas genéricas):
- `schedule_continental_cup_if_due(game, config, rng)` — dispara no ano
  certo do ciclo (ver seção 3).
- `run_qualifying(...)` — só quando `config.qualifying == Full`.
- `select_guest_nations(...)` — só quando `config.guest_confederation` tem
  valor: pega as `guest_count` seleções da confederação convidada com maior
  `reputation` no momento do sorteio.
- `draw_and_schedule_finals(...)` — sorteio + grupos + mata-mata via
  `group_stage::generate_group_knockout_cup_with_groups`.
- `process_continental_cup_fixtures_due(...)` — chamado do `turn/mod.rs`,
  espelhando `national_team::process_national_team_fixtures_due`.
- `apply_live_match_report(...)` — contraparte interativa, espelhando a que
  já existe para seleção/Copa do Mundo.
- `record_champion(...)` — grava em `world_history` (seção 4).

`world_cup.rs` não muda. As particularidades das 6 confederações e da
repescagem intercontinental continuam bespoke ali.

### 2. Eurocopa

- Confederação: UEFA (~55 seleções).
- Eliminatória própria (`QualifyingMode::Full`), **distinta** da eliminatória
  da Copa do Mundo — grupos de qualificação, campanha espalhada por 2
  temporadas ao longo do ciclo de 4 anos (mesmo padrão "full campaign" já
  usado na Copa do Mundo), por 24 vagas.
- Fase final: 24 seleções, 6 grupos de 4 (`qualifiers_per_group: 2`,
  `best_third_qualifiers: 4`) + mata-mata a partir das oitavas.
- Sem convidados fora da UEFA (`guest_confederation: None`).

### 3. Copa América

- Confederação: CONMEBOL (10 seleções).
- Sem eliminatória própria (`QualifyingMode::DirectEntry`) — as 10 entram
  direto na fase final, real demais poucas pra precisar de grupo de
  qualificação.
- +6 convidadas: as 6 seleções CONCACAF de maior `reputation` no momento do
  sorteio (`guest_confederation: Some(Concacaf), guest_count: 6`).
- Fase final: 16 seleções, 4 grupos de 4 (`qualifiers_per_group: 2`,
  `best_third_qualifiers: 0`) + mata-mata direto a partir das quartas.

### 4. Calendário

- Cadência de 4 em 4 anos cada, caindo no meio do ciclo da Copa do Mundo:
  Copa do Mundo no ano `X` (já codificado como `year % 4 == 2`), Eurocopa e
  Copa América no ano `X + 2` (mesmo ano uma da outra, mesma janela de
  junho da fase final).
- Reaproveita as 5 janelas internacionais fixas por temporada já existentes
  — nenhuma data nova precisa ser reservada. Eliminatória da Eurocopa ocupa
  janelas das 2 temporadas anteriores ao ano `X + 2`, do mesmo jeito que a
  eliminatória da Copa do Mundo já ocupa as janelas antes do ano `X`.
- Risco a validar: nos anos em que a eliminatória da Copa do Mundo e a da
  Eurocopa/Copa América coexistem no calendário do manager (ciclos se
  sobrepõem ao longo de uma carreira longa), confirmar que
  `shift_fixtures_off_reserved_dates` já cobre a soma de todas as janelas
  reservadas na temporada — não é um mecanismo novo, mas precisa de teste
  específico pra essa sobreposição.

### 5. Dados

- Novos campos em `WorldHistoryArchive` (`domain/src/world_history.rs`),
  espelhando `world_cup_champions`/`world_cup_hosts`:
  `euro_champions: Vec<EuroChampionRecord>`, `euro_hosts: Vec<EuroHostRecord>`,
  `copa_america_champions: Vec<CopaAmericaChampionRecord>`,
  `copa_america_hosts: Vec<CopaAmericaHostRecord>` — mesmo shape
  (`year, nation_code, nation_name`).
- Migration de DB nova (próximo número sequencial após v046) pra persistir
  os 4 campos.
- Partidas usam `FixtureData.competition = "InternationalNation"` (mesmo
  enum de hoje), diferenciadas por `competition_id` — sem novo variant.

### 6. Frontend

- Telas de calendário/convocação/partida (Fase 5) já tratam
  `NationalTeam.fixtures` de forma genérica — checar na prática se
  Eurocopa/Copa América aparecem sem mudança de UI; se precisar de ajuste
  pontual (ex: rótulo da competição), é UI menor, não nova tela.
- Hall da Fama: duas novas seções "Campeões da Eurocopa" e "Campeões da
  Copa América", espelhando a seção "Campeões da Copa do Mundo" já
  implementada (`HallOfFameWorldTab.tsx`), mais entrada correspondente em
  `deriveMostSuccessfulWorldCupNations`-style (uma função por torneio, ou
  generalizar a existente pra aceitar a lista de campeões como parâmetro).

### 7. Ordem de entrega

Mesmo entrando "as duas juntas" nesta spec, a implementação é sequenciada:
1. **Onda A** — módulo `continental_cup.rs` genérico + Eurocopa completa
   (caso mais complexo: eliminatória real + melhores terceiros). Valida a
   abstração.
2. **Onda B** — Copa América reaproveitando o mesmo módulo (mais simples:
   sem eliminatória, só a regra de convidados).

### 8. Fora de escopo (adiado, não descartado)

- Outras copas continentais (África/Ásia/Concacaf) — mesma decisão já
  tomada na spec da Fase 5.
- Artilheiro histórico por edição de Eurocopa/Copa América (mesma limitação
  já documentada pro artilheiro da Copa do Mundo: motor não persiste
  goleadores por torneio hoje).
- Regra de repescagem/playoff intercontinental pra Eurocopa/Copa América —
  só a Copa do Mundo tem essa complexidade adicional.

## Riscos principais

- Generalizar `GroupStageConfig`/`generate_group_knockout_cup_with_groups`
  pra um sorteio com cabeças-de-chave por confederação (Eurocopa não tem o
  problema de "cap por confederação" da Copa do Mundo, já que é
  mono-confederação — sorteio pode ser mais simples, por reputação/ranking).
- Seleção de convidados da Copa América por `reputation` pode oscilar entre
  temporadas se a IA joga muitos amistosos — confirmar que o sorteio trava o
  campo (`reputation` no momento do sorteio) e não recalcula depois.
- Overlap de calendário Copa do Mundo × Eurocopa/Copa América em carreiras
  longas (seção 4) — precisa de teste dedicado, não só teste unitário por
  torneio isolado.
