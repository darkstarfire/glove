# Proposal

## Why

A Busca Rápida do Glove só acha apps, painéis das Preferências e arquivos, e só sabe "abrir". Lançadores
atuais (a referência é o Tinycast, do macOS) fazem do mesmo painel o lugar de fazer contas, rodar
comandos do sistema, colar do histórico, arrumar janelas e inserir emoji e trechos de texto. O pedido
de 14/12/2026 é recriar essas funcionalidades no Glove, com código próprio em Rust sobre o glove-ui
(o Tinycast é Swift/AppKit e AGPL-3.0: nada do código dele é reaproveitado).

## What Changes

Em quatro etapas publicáveis, cada uma com versão própria:

- **Etapa 1 — Busca Rápida como lançador**
  - Ações por resultado: Enter (principal), Ctrl+Enter (segunda: mostrar no Arquivos ou copiar) e
    Ctrl+K (menu de ações do item, filtrável).
  - Calculadora na própria linha de busca: contas, porcentagem, conversão de unidades e temperatura;
    Enter copia o resultado.
  - Ações do sistema pesquisáveis (bloquear, dormir, reiniciar, desligar, encerrar sessão, protetor de
    tela, esvaziar e abrir o Lixo, mudo e volume, tocar/pausar e faixas, mostrar a mesa, alternar
    claro/escuro, ocultar os outros apps), com confirmação nas destrutivas.
  - Arquivos: todas as palavras digitadas em qualquer ordem, vista de recentes, filtro por tipo,
    Olhada Rápida (Ctrl+Y), copiar caminho/nome, mover para o Lixo.
  - Atalhos web (quicklinks), apelidos e favoritos, e comandos próprios (linha de shell com argumento).
- **Etapa 2 — Histórico da área de transferência no painel**: busca, filtro por tipo, fixar itens,
  colar como texto puro, colar em sequência, guardar entre sessões (com prazo), apps excluídos.
- **Etapa 3 — Arrumar janelas**: metades, quartos, terços, maximizar, quase maximizar, centralizar,
  restaurar, maior/menor, mover para o outro monitor, folga entre janelas; cada comando na Busca e
  com atalho configurável.
- **Etapa 4 — Emoji e símbolos, e trechos de texto**: seletor pesquisável com os mais usados primeiro;
  trechos com nome e palavra-chave, colados pelo painel.

Fora do escopo (decisão desta proposta): rodar extensões do Raycast e importar configuração do
Raycast; IA (chat, pergunta rápida, ações sobre texto selecionado); ditado; câmera; agenda e reuniões;
notas (o Glove já tem Notas); sincronização em nuvem; desinstalador de apps; arranjos salvos de várias
janelas ("rooms"); cotação de moedas e criptomoedas (exige rede); dicionário.

## Capabilities

### New Capabilities
- `quick-search`: o painel da Busca Rápida — o que ele acha, como ordena, as ações de cada resultado,
  a calculadora, as ações do sistema, atalhos web, apelidos, favoritos e comandos próprios.
- `clipboard-history`: o histórico da área de transferência — o que guarda, por quanto tempo, como se
  busca, fixa e cola.
- `window-tiling`: os comandos que posicionam e dimensionam a janela em uso.
- `emoji-picker`: o seletor de emoji e símbolos.
- `text-snippets`: os trechos de texto guardados e como são inseridos.

### Modified Capabilities

Nenhuma (`capture-clipboard` trata só da cópia do editor de captura e não muda).

## Impact

- `crates/compositor/src/search.rs` (resultados, ações, telas empilhadas), `input.rs` (teclas do
  painel e atalhos novos), `clipboard.rs` (persistência, fixados, busca), `shell.rs` (geometria das
  janelas, ações do sistema), `render.rs`.
- `ui/crates/paint/src/chrome.rs` (linhas com ação, barra de ações, grade de emoji, pré-visualização)
  e `ui/crates/config/src/lib.rs` (preferências novas, ações de atalho novas): componentes nascem no
  glove-ui e depois são usados.
- `crates/prefs` (painéis Busca, Teclado ▸ Atalhos, Janelas), `locales/en.po`.
- Dependência nova: nenhuma obrigatória; a tabela de emoji vem do Unicode (arquivo de dados no
  repositório).
- Dados do usuário novos em `~/.local/share/glove/` (histórico e fixados) e `~/.config/glove/`
  (trechos, atalhos web, apelidos).
