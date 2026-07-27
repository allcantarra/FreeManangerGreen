# Roteiro de Teste — Onda 0 (avaliar a fundação jogando)

**Objetivo:** jogar 1 temporada no OFM avaliando o que fica, o que muda e o que falta para o Onze. Anote na tabela final. Não é para "zerar" — é diagnóstico.

## Setup (5 min)
- [ ] Crie o manager, escolha um clube **médio** (nem gigante, nem lanterna) — revela mais do jogo.
- [ ] Idioma: teste o pt-BR atual. Anote toda string estranha/faltando (vai direto para a Onda 1).

## Bloco 1 — Simulação (o coração; 1ª–5ª rodada)
Assista **2 partidas ao vivo** e simule o resto instantâneo.
- [ ] O placar parece futebol? (2–3 gols/jogo na média, sem 7×5 frequente)
- [ ] Zebra acontece? Time fraco ganha às vezes — mas raramente?
- [ ] O feed de eventos conta uma história ou é ruído?
- [ ] Substituições e mudança de tática no meio do jogo têm efeito perceptível?
- [ ] IA adversária reage ao placar (perde → ataca, ganha → segura)?
- [ ] **Anti-frustração:** quando você perde, dá para entender POR QUÊ? (Onze exige a quebra dos modificadores — DESIGN §8; provavelmente lacuna)

## Bloco 2 — A cara Brasfoot (a distância da Onda 1)
- [ ] Os 18 atributos na tela de jogador: quanto disso é ruído? A tela de elenco resolve com Força única + 4 atributos?
- [ ] Densidade: quantos cliques para escalar, ver tabela, decidir venda? (Brasfoot = tudo em 1–2)
- [ ] Posições: a nomenclatura serve para o público BR?

## Bloco 3 — Gestão (semanas de jogo)
- [ ] Treino (foco/intensidade/agenda): você sente a evolução dos jovens ou é abstrato?
- [ ] Finanças: receitas/despesas fazem sentido? Dá para quebrar o clube?
- [ ] Diretoria/objetivos: existe pressão real? Demissão acontece? (Onze quer confiança multifator — §14.1)
- [ ] Staff: contratar melhora algo perceptível?

## Bloco 4 — Mercado (janela de transferência)
- [ ] Negociação: tem contraproposta ou é aceita/recusa seco?
- [ ] A IA compra/vende sozinha? O mercado parece vivo?
- [ ] Scouting: a névoa de informação existe? Vale o custo?
- [ ] Jovens/base: existe categoria de base? Promoção? (lacuna esperada → Onda 3)

## Bloco 5 — O mundo (fim da temporada)
- [ ] Notícias/inbox: o mundo "respira" ou só reporta placares?
- [ ] Acesso/rebaixamento funcionam? A temporada seguinte continua coerente (idades, contratos, evolução)?
- [ ] Premiações/artilharia/recordes: o que existe? (Onze quer recordes persistentes + lendas — §20–21)
- [ ] Fim de temporada: o resumo dá orgulho/vergonha da campanha?

## Bloco 6 — Técnico (transversal)
- [ ] Save/load: rápido? Confiável? Testar fechar no meio da partida.
- [ ] Performance: alguma tela trava? Avanço de dia é rápido?
- [ ] Bugs: anotar TUDO com passo-a-passo mínimo.

## Tabela de veredito (preencher no fim)
| Sistema | Nota 1–5 | Fica / Muda / Falta | Observação |
|---|---|---|---|
| Simulação de partida | | | |
| Partida ao vivo (UX) | | | |
| Telas/densidade | | | |
| Treino | | | |
| Finanças | | | |
| Diretoria | | | |
| Mercado/transferências | | | |
| Scouting | | | |
| Notícias/mundo | | | |
| Fim de temporada | | | |
| pt-BR | | | |

**Critério de sucesso da Onda 0:** terminar a temporada SEM abandonar por tédio ou frustração técnica. Se abandonar, anotar exatamente onde e por quê — esse ponto é a prioridade nº 1 do rework.
