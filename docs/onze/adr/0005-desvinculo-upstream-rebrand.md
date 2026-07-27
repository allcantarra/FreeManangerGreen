# ADR-0005 — Desvínculo do remote upstream e rebranding pra FreeManangerGreen

**Data:** 2026-07-27 · **Status:** aceito · **Reverte parte de:** ADR-0001

## Contexto

ADR-0001 registrou "upstream mantido como remote para cherry-pick de correções"
como consequência aceita do fork. Na prática, o projeto divergiu o suficiente
(Fase 5 completa, Copa do Mundo/Euro/Copa América, Hall da Fama redesenhado,
sistema de cores real, etc.) que essa intenção original deixou de fazer
sentido: o projeto tem identidade própria, repositório próprio
(`github.com/allcantarra/FreeManangerGreen`), e não deve aparecer vinculado
organizacionalmente ao OpenFootManager — só como crédito de origem.

## Decisão

1. **Remote do git**: `origin` deixou de apontar pro repositório upstream
   (`openfootmanager/openfootmanager`) e passou a apontar exclusivamente pro
   repositório próprio. Nenhum remote de upstream é mantido — se no futuro
   fizer sentido trazer uma correção específica de lá, isso é feito
   manualmente (patch/cherry-pick avulso), não por um remote permanente.
2. **Créditos**: preservados no `README.md` (seção "Credits & Attribution")
   e no aviso de copyright ali reproduzido, conforme exigido pela GPLv3 — o
   `LICENSE.md` (texto legal puro da FSF) não é alterado.
3. **Rebranding visível ao jogador**: nome do produto trocado de "OpenFoot
   Manager"/"Sturdy Robot" pra "FreeManangerGreen" em:
   - `tauri.conf.json` (`productName`, título da janela).
   - `app.name`/`app.publisher` nos 11 locales de i18n.
   - Textos de ajuda/descrição do `ofm-cli`, `sim-bench`, e do servidor MCP.
4. **Identificador do app** (`identifier` no `tauri.conf.json`) também
   trocado, de `com.sturdyrobot.openfootmanager` pra
   `com.allcantarra.freemanangergreen` — decisão consciente do usuário,
   sabendo que isso muda a pasta de dados do app
   (`%APPDATA%/<identifier>` no Windows). Os dados existentes (saves,
   perfis, configurações, pacotes, retratos gerados) foram copiados da
   pasta antiga pra nova antes da troca; a pasta antiga não foi apagada.

## Consequências

- Nenhuma dependência de código ou processo neste projeto depende mais do
  remote upstream existir ou estar acessível.
- Identificadores internos de build (nome do pacote `package.json`, nomes
  de crate Rust como `openfootmanager`/`openfootmanager_lib`) **não** foram
  alterados — são invisíveis ao jogador e mudar isso é um refactor
  estrutural maior sem ganho de branding proporcional; fica pra uma decisão
  futura separada, se algum dia fizer sentido.
- Instalações futuras a partir de um build limpo (sem a cópia manual feita
  aqui) vão começar com uma pasta de dados vazia sob o novo identifier —
  comportamento esperado de qualquer troca de identifier, documentado aqui
  pra não ser confundido com bug.
