# Diagnóstico da Onda 0 — resultado do playtest (22/07/2026)

Fonte: ROTEIRO_ONDA0 preenchido pelo Leonardo após jogar. Resumo executivo e backlog priorizado.

## O que está sólido (não mexer agora)
- **Performance: 5** — telas rápidas, avanço de dia rápido, sem travamento
- **Save/load** confiável
- **Partida ao vivo (UX): 4** — gostou bastante
- **Telas/densidade: 4** — escalar/tabela/vender em poucos cliques
- Nomenclatura de posições serve para o BR
- Zero bugs encontrados

## As dores, por gravidade

### 🔴 Crítico — Simulação (nota 1)
1. **Sem explicação de derrota** — perder não ensina nada; falta a quebra dos modificadores (DESIGN §8: mando, moral, dia-de-jogo, tática) guiando o que melhorar. *A maior lacuna apontada.*
2. **Zebra quase impossível** — time fraco não ganha; falta o "dia de jogo" gaussiano e a pilha de modificadores (§8/§9.2)
3. **Feed de eventos = ruído** — não conta história (§22 motor de narrativa)
4. **IA adversária não reage bem ao placar** (§9.7)

### 🟡 Importante — Gestão
5. **Treino genérico** — pediu: treino recomendado por jogador/time (encaixa no auxiliar técnico delegável, §24.1–24.2 "sugerir e aprovar")
6. **Finanças confusas** — ganhar dinheiro no início é opaco; patrocínio/campanha limitados (§14.7)
7. **Diretoria fraca (nota 2)** — sem pressão real (§14.1 confiança multifator)
8. **Mercado: negociação seca, IA não vive o mercado, sem névoa de scout** (§16)

### 🟢 Polimento
9. **pt-BR formal demais** — quer linguagem informal/futebolística
10. **Onboarding** — sem tutorial guiado; falta o "fazendo isso acontece aquilo" nas ações (§23.3 tutorial sobreposto + tooltips de consequência)
11. **Placares dos outros jogos em tempo real durante a partida, estilo Brasfoot** (§23.2 tela Partida: "jogos da rodada")
12. Notícias simples demais; base/juniores genéricos; premiações existem mas rasas

## Reordenação das ondas (consequência do diagnóstico)

A simulação nota 1 muda a prioridade: **a "alma" (antiga Onda 2) vem antes da identidade visual**. Nova ordem:

| Onda | Conteúdo | Por quê |
|---|---|---|
| **1 — Partida com alma** | Pilha de modificadores + dia-de-jogo (zebra) → tela pós-jogo com quebra explicativa (anti-frustração) → IA reativa ao placar → placares da rodada ao vivo | Ataca a nota 1 e o pedido nº 1 (explicação de derrota) |
| **2 — Identidade** | 4 atributos derivados + Força, pt-BR informal, tooltips de consequência, tutorial | Era a Onda 1; desce porque as telas já estão boas (nota 4) |
| **3 — Gestão viva** | Diretoria multifator, treino recomendado, finanças claras + patrocínios, mercado com contraproposta/IA/névoa | Dores 🟡 |
| 4+ | Mundo vivo, plataformas, multiplayer, sandbox | Como no plano v3.0 |

## Próximo código (primeiro spike)
`forcaEfetiva` com pilha de modificadores + `modificadorDiaDeJogo` no crate `engine`, validado no `sim-bench` (alvo: zebra 12–18% com gap ≥15) — e o event log ganhando os dados para a tela pós-jogo explicativa.
