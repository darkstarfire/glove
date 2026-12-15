# Tasks

## 1. Medição

- [x] 1.1 Amostras nos testes de `crates/welcome/src/extras/`: os-release de Debian 13, Ubuntu 24.04, Mint 22 e Fedora; `debian.sources` (deb822) e `sources.list` clássico, com uma linha de terceiros; árvores `/sys/bus/pci` mínimas com NVIDIA, AMD, Intel Wi-Fi, Realtek e Broadcom; `cpuinfo` Intel e AMD.
- [x] 1.2 Testes que rodam `bash -n` (e `shellcheck`, se houver) sobre cada roteiro gerado. (O `shellcheck` não está instalado nesta máquina; vale o `bash -n`, e um teste roda de verdade a parte dos repositórios em cópias.)

## 2. Módulo extras

- [x] 2.1 `system.rs` e `hardware.rs` com a raiz trocável; testes com as amostras.
- [x] 2.2 `sources.rs`: deb822 e clássico, idempotente, cópia; testes.
- [x] 2.3 `catalog.rs` e `plan.rs`: opções, dependências entre elas, o roteiro com marcadores e a parte da pessoa; testes de cada combinação.

## 3. Kit e Preferências

- [x] 3.1 `admin.rs` das Preferências vira `glove_ui::admin`; as Preferências usam o do kit; testes das Preferências passando.
- [x] 3.2 Botão "Drivers, Codecs e Ferramentas…" em Atualização de Software.

## 4. Assistente

- [x] 4.1 Etapas "Drivers e codecs" e "Desenvolvimento" (aviso onde não vale; "Instalado"; dependências entre caixas).
- [x] 4.2 Etapa "Instalando": senha, andamento, resultado por parte, "Tentar de Novo"; o simulador do `GLOVE_TEST=1`.
- [x] 4.3 Modo `--extras`.
- [x] 4.4 Traduções em inglês de todos os textos novos.

## 5. Ajuda e verificação

- [x] 5.1 Página da Ajuda da tela e menção nas páginas do assistente e de Atualização de Software.
- [x] 5.2 Sessão oculta (claro e moderno escuro): as etapas, a instalação simulada até o fim, o `--extras` e o botão; medir o quadro.
- [x] 5.3 Testes de todos os pacotes; PLANO atualizado; publicar. A instalação real com senha fica para o usuário conferir (PLANO 40.6).
