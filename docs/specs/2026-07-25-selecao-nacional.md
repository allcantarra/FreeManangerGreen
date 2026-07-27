# Fase 5 — Gestão de Seleção Nacional (clube + seleção)

Status: aprovado, em implementação.

## Contexto

Hoje seleções são 100% auto-simuladas (`national_team.rs`): scoreline via
força de elenco (OVR médio do XI mais forte → Poisson), sem vínculo de
carreira do manager, sem interação do usuário. Comentário no código:
"National teams are non-playable in this milestone".

Eliminatórias da Copa do Mundo já existem e funcionam de verdade
(`world_cup.rs`): confederações reais, CONMEBOL/OFC liga única, demais em
grupos de até 6, vagas diretas + repescagem intercontinental. Ficam como
estão — só conectadas ao novo gameplay interativo.

## Objetivo

Manager pode acumular clube + seleção nacional (convite por desempenho),
convocar jogadores, escalar e jogar partidas de seleção ao vivo (mesmo motor
do clube), disputando Copa do Mundo (eliminatórias existentes), Copa América
e Eurocopa (eliminatórias novas). Todas as outras ~200 seleções continuam
100% auto-simuladas, sem qualquer mudança de comportamento.

## Design

### 1. Vínculo Manager↔Seleção
- `Manager.national_team_id: Option<String>` (novo campo, `#[serde(default)]`)
  — coexiste com `team_id`, não substitui.
- `NationalTeam.manager_name: Option<String>` → `NationalTeam.manager_id:
  Option<String>` (aponta pro `Manager.id`).
- Isolamento: só a seleção cujo `manager_id` bate com o manager do jogador
  sai do modo auto-simulado. As demais seguem exatamente como hoje —
  nenhuma mudança de comportamento pra elas.

### 2. Convite da federação
- Espelha `ai_hiring.rs` (contratação de clube por IA), adaptado pra
  seleção: seleções sem técnico avaliam managers elegíveis periodicamente
  (reputação do clube acima de limiar + nacionalidade/vínculo de sucesso no
  país) e disparam convite.
- Usuário aceita ou recusa. Aceitar não larga o clube — soma o cargo.
- Fora de escopo nesta fase: demissão do cargo de seleção por resultado
  ruim (só saída voluntária).

### 3. Convocação e partida ao vivo
- Nova tela de convocação: lista jogadores elegíveis por `football_nation`,
  filtra lesão/suspensão, monta lista de 23-26.
- Partidas reaproveitam o motor `MatchSimulation` já usado pro clube (mesma
  UI de tática/substituição), controlando a seleção do jogador em vez do
  time de clube.

### 4. Calendário e fadiga
- Janelas FIFA (`process_national_team_fixtures_due`) já rodam em datas
  separadas do calendário de clube — sem jogo simultâneo.
- Fadiga/lesão de convocado carrega de volta pro clube via
  `apply_carry_back` (já existe, sem mudança de regra).

### 5. Copa América + Eurocopa
- Copa América: 10 seleções CONMEBOL entram direto (sem eliminatória
  própria, como no mundo real) + convidados até completar o campo.
- Eurocopa: eliminatória própria por grupos (distinta da eliminatória da
  Copa do Mundo), 24 vagas na fase final.
- Ambas reaproveitam `GroupStageConfig`/`generate_group_knockout_cup_with`
  (mesmo padrão usado no Mundial de Clubes da Fase 4).

### 6. Fora de escopo (adiado, não descartado)
- Seleções de base (sub-20/sub-23/olímpica).
- IA disputando cargo de seleção (só o manager humano pode ser convidado).
- Demissão do cargo de seleção.
- Outras copas continentais (África/Ásia/Concacaf).
- Eliminatórias da Copa do Mundo: **dentro** do escopo, sem mudança de
  formato — só conectadas ao gameplay interativo.

## Riscos principais
- Reaproveitar `MatchSimulation` pra seleção sem quebrar o fluxo de clube —
  precisa generalizar o que hoje assume `Team`, sem duplicar o motor.
- UI de convocação é a peça mais cara — não existe nada hoje pra seleção.
