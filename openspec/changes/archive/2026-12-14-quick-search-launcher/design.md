# Design

## Context

Ver `proposal.md` (motivo e escopo) e `resources.md` (fontes). Hoje a Busca Rápida vive no compositor
(`search.rs`): três tipos de alvo, uma ação ("abrir"), teclas tratadas em `input.rs`, painel pintado
uma vez por `chrome::quick_search*` e enviado como textura. O histórico da área de transferência
também vive no compositor (`clipboard.rs`), só na memória, mostrado como menu. Não há encaixe de
janelas. O app Caracteres não tem emoji nem busca.

Restrições: tudo desenhado pela GPU; componente novo nasce no glove-ui e depois é usado; testes
visuais só na sessão oculta; sem sudo; textos novos com tradução em `locales/en.po`.

## Goals / Non-Goals

**Goals:**
- Um modelo único de "resultado com ações" que sirva a apps, arquivos, contas, ações do sistema,
  histórico, janelas, emoji e trechos.
- Telas empilhadas no mesmo painel (Busca → Arquivos / Histórico / Emoji / Trechos / Ações), com Esc
  voltando uma tela.
- Nenhuma tecla da Busca trava o quadro: trabalho pesado fora da thread do compositor.

**Non-Goals:**
- Sistema de extensões de terceiros, IA, expansão automática de trechos ao digitar em outros apps.
- Trocar o índice de arquivos por um serviço próprio (segue o índice leve em thread).

## Decisions

1. **O painel continua no compositor.** Alternativa: app à parte com janela de camada. Fica no
   compositor porque já é assim, abre sem custo de processo, enxerga janelas e área de transferência
   sem protocolo novo e é desenhado no mesmo quadro. O que é lento (índice, OCR não há, leitura de
   disco) roda em thread e chega por canal do calloop, como o índice de hoje.
2. **`search.rs` vira um módulo `search/`**: `mod.rs` (painel, pilha de telas, teclas), `providers/`
   (apps, prefs, files, calc, system, links, commands, windows), `actions.rs`. Cada provedor devolve
   `Row { section, icon, title, subtitle, actions: Vec<Action> }`; a primeira ação é a do Enter, a
   segunda a do Ctrl+Enter. Alternativa de um `enum Target` crescendo foi descartada: cada recurso
   novo mexeria em todos os `match`.
3. **Calculadora própria**, em crate sem dependências (`crates/calcexpr` ou módulo do `glove-calc`
   reaproveitado se o analisador dele servir — conferir na tarefa 2.1): analisador descendente
   recursivo, números decimais com vírgula ou ponto, tabela de unidades por dimensão. Quem julga: o
   corpus de 120 expressões com respostas calculadas à mão/por `bc`, independente do código novo.
4. **Ações do sistema reusam os `MenuAction` existentes** (`Lock`, `Sleep`, `Restart`, `ShutDown`,
   `LogOut`, `EmptyTrash`) e os caminhos de volume e mídia das teclas; a confirmação é uma tela do
   próprio painel, não uma janela.
5. **Componentes no glove-ui** (`chrome.rs`): linha com subtítulo e dica de ação, rodapé de ações,
   lista de ações, grade de células (emoji), painel de pré-visualização. Pintados uma vez por estado
   e enviados como textura; a seleção é um retângulo desenhado pela GPU por cima, para não repintar a
   lista a cada seta.
6. **Histórico persistente em arquivo próprio** (`~/.local/share/glove/clipboard/`: índice em texto +
   um arquivo por item grande, modo 0600), gravado fora do quadro. Alternativa SQLite descartada: é
   dependência nova para 1.000 itens. De fábrica segue só na memória.
7. **Encaixe de janelas**: função pura `tile(area, command, gap, min_size) -> Rect` com testes; a
   aplicação usa o caminho de redimensionar e a animação de janelas existentes. A posição anterior
   fica guardada por janela (só na memória).
8. **Emoji**: tabela gerada de `emoji-test.txt` do Unicode por um script em `tools/`, com nomes em
   português vindos do CLDR; entra no binário como dados. Desenho pela fonte de emoji colorido do
   sistema, via o caminho de glifos coloridos do glove-paint (conferir suporte na tarefa 5.1; se não
   houver, é a primeira tarefa da etapa).
9. **Colar no app em uso**: mesmo mecanismo do histórico de hoje (pôr na área de transferência e
   injetar Ctrl+V, Ctrl+Shift+V em terminais).

Quem julga o resultado: testes de unidade (calculadora, geometria, marcadores, casamento de nomes),
`GLOVE_PROF` na sessão oculta para os tempos, e capturas nos quatro temas comparadas com as páginas
de `resources.md`.

## Risks / Trade-offs

- [O painel cresce e o compositor fica mais pesado] → provedores preguiçosos: só carregam ao abrir a
  tela deles; nada roda com o painel fechado, exceto o histórico, que já roda.
- [Comando próprio é uma linha de shell] → roda só por escolha explícita, como o usuário, e a tela de
  criação mostra a linha inteira; nunca vem de arquivo baixado.
- [Histórico em disco guarda dado sensível] → desligado de fábrica, 0600, senhas e apps excluídos
  nunca gravados, "Apagar Tudo" apaga do disco.
- [Glifos de emoji coloridos podem não existir no glove-paint] → etapa 4 começa por isso; sem fonte,
  aviso em vez de quadrados.
- [Atalhos de janela colidem com os atuais (Super+Setas)] → de fábrica só os que não colidem; o resto
  o usuário define.

## Migration Plan

Cada etapa sai numa versão própria. As preferências novas têm padrão que reproduz o comportamento de
hoje (ações do sistema ligadas, histórico só na memória, encaixe sem atalhos que colidam). Voltar
atrás é reverter a versão: nenhum formato existente muda.

## Open Questions

- Atalhos de fábrica do encaixe de janelas (decidir na tarefa 4.4, olhando a tabela de atalhos atual).
