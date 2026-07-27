# Hall da Fama — Recordes e Estatísticas (redesign)

Status: aprovado, em implementação.

## Problema

Hall da Fama hoje só lista "campeão de cada liga, de cada ano" — sem
curadoria, sem contexto de qual competição, sem recordes interessantes.

## Objetivo

Substituir a lista plana por recordes de verdade, populados com dado real
já existente (é isso que faz um Hall da Fama valer a pena), crescendo
organicamente conforme a carreira do jogador avança (tudo que acontece
DEPOIS do início da carreira é real dentro do universo do save, mesmo sem
vir de dado histórico real-mundo).

## Categorias (todas aprovadas, ordem de prioridade)

### 1. Clube (prioridade alta)
- Maior campeão — mais títulos, por competição quando souber qual.
- Melhor campanha — mais pontos / melhor saldo numa temporada campeã.
- Maior sequência de títulos seguidos (mesma competição, temporadas
  consecutivas).
- Temporada invicta mais recente (0 derrotas numa temporada campeã).
- Maior goleada (maior saldo de gols numa partida — só a partir de partidas
  jogadas dentro do save; histórico real-mundo não tem placar partida a
  partida importado).

### 2. Indivíduo (prioridade alta)
- Artilheiro histórico (soma de gols na carreira, todos os jogadores).
- Recordista de partidas (soma de aparições na carreira).
- Melhor temporada individual (mais gols numa única temporada).
- Mais Chuteiras de Ouro vencidas (contagem de golden_boot por jogador).
- Craque de um clube só (mais aparições por um único clube).
- Contratação mais cara / melhor achado (do histórico de transferências).
- Estreante mais jovem / artilheiro mais jovem.

### 3. Técnico
- Mais títulos na carreira (`ManagerCareerStats.trophies`, já existe).
- Melhor aproveitamento (`Manager.win_rate()`, já existe).
- Mais tempo no cargo num clube só (maior intervalo start/end em
  `career_history`).

### 4. Seleções / Copa do Mundo
- País mais vitorioso (`world_cup_champions`, já existe).
- Artilheiro histórico da Copa (soma de gols em partidas de Copa do Mundo —
  varre `GoalEvent` nos fixtures das competições de Copa já disputadas).

### 5. Zebra do ano / momentos marcantes
- Maior zebra de copa: maior vitória (por saldo de gols) de um time de
  reputação bem menor sobre um de reputação bem maior, dentre as partidas de
  copa já disputadas no save.

## Mudança de schema necessária

`TeamSeasonRecord` (domain::team) ganha `competition_name: Option<String>`
— populado:
- No histórico real importado: `team_competitions_seasons.csv` já tem
  `competition_name` por (clube, temporada) — só precisa ser propagado pelo
  pipeline Python até `TeamHistoryEntryDef`.
- No jogo ao vivo: `end_of_season.rs` já tem a competição em mãos no momento
  de gravar o `TeamSeasonRecord` da temporada.
- Histórico fabricado (backstory): fica `None` — não finge saber qual
  competição, mesma lógica do `is_real`.

## Onde vive a lógica

Segue o padrão já usado em `HallOfFameWorldTab.model.ts`: dado bruto no
backend (season/history/fixtures), agregação em records/estatísticas feita
no frontend (TypeScript), sem duplicar lógica de agregação em Rust. Só a
adição do `competition_name` mexe no backend.

## Fora de escopo nesta rodada
- Rating/clean-sheet real (Melhor Jogador do Ano / Melhor Goleiro do Ano
  seguem fabricados — não aparecem como recorde "real").
- Sequência de invencibilidade partida-a-partida cruzando temporadas
  (só temporada inteira invicta, dado que só temos agregado por temporada
  para o histórico importado).
