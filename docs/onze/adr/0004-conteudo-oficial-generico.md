# ADR-0004 — Conteúdo oficial 100% genérico; dados reais nunca distribuídos

**Data:** 2026-07-22 · **Status:** aceito

## Contexto
Nomes de clubes, jogadores, ligas e marcas reais são protegidos (marca, direito de imagem/arena — rigoroso no Brasil). O plano antigo previa um "pack real" opcional distribuído pelo próprio projeto, o que mantinha a exposição legal conosco.

## Decisão
1. O download oficial contém **somente mundo fictício** (world generation).
2. O projeto fornece a **ferramenta**: editor in-game + formato de pack aberto (clubes, jogadores, ligas, troféus, patrocínios, uniformes) + import/export.
3. Packs com nomes reais são criação e responsabilidade **da comunidade**. Canais oficiais não hospedam nem destacam packs com marcas reais.
4. O editor nunca sugere/autocompleta nomes reais.
5. Pipeline de dados reais (transfermarkt-datasets etc.) é ferramenta **interna de calibragem** — extrai distribuições estatísticas para realismo do mundo fictício; nomes reais nunca chegam ao produto.
6. Sem escudos/fontes/trade dress de clubes reais, inclusive em marketing.

## Precedentes
PES/eFootball (option files), Football Manager (times BR fictícios + real name fix comunitário), Brasfoot (patches da comunidade).

## Consequências
- Exposição legal minimizada: quem distribui nomes reais responde por eles.
- O editor/sandbox deixa de ser "feature de modding" e vira **peça central da estratégia legal** (Onda 6).
- LEGAL.md formalizará esta política.
