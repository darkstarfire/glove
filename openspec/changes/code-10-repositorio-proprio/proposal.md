## Why

O usuário decidiu em 27/12/2026 tirar o Glove Code do repositório `glove` e torná-lo um projeto
independente. O plano diretor (`ROADMAP-GLOVE-OS.md` §3) pedia "uma razão concreta, proposta e
aprovada" para separar um app. As razões são duas:

1. **O gcode como produto.** Ele deve rodar em qualquer Linux com Wayland, não só no Glove, com
   versões, CI e pacotes próprios.
2. **O que vem a seguir.** A tela em XML com estilos, o front com backend em qualquer linguagem e
   o Desenhador de Telas vão fazer o gcode crescer muito. Separar agora custa menos que separar
   depois. O formato e o carregador ficam no glove-ui, e o desenhador já nasce no repositório do
   gcode.

## Decisões do usuário (27/12/2026)

- **O nome do repositório:** `glove-code` (`github.com/fabioaacarneiro/glove-code`). O comando continua `gcode`,
  e o app continua "Glove Code".
- **No Glove OS:** o gcode vem como pacote `.deb`, que o CI do gcode publica no mesmo apt do Glove. As versões
  dos dois ficam independentes de verdade, e o gcode sai do binário multicall `glove-apps`.
- **Quem cria o repositório:** o Claude, com o `gh`, na conta do usuário.

## What Changes

1. **Levantamento:** tudo o que o gcode usa do Glove, e o que ele faz quando roda fora dele:
   - o menu na barra do sistema: fora do Glove, uma barra de menus dentro da janela;
   - os diálogos em janela própria;
   - o Finder e o chaveiro;
   - o binário multicall `glove-apps`;
   - a Ajuda.
2. **Separar:**
   - o repositório novo, com o histórico de `crates/code` (git filter-repo);
   - o glove-ui como submódulo;
   - o `glove-term` (a grade do terminal) indo para o glove-ui, que serve aos dois;
   - as páginas da Ajuda do gcode indo junto.
3. **CI e pacotes:**
   - a versão própria (gcode 1.0, …);
   - os testes no CI;
   - o `.deb` publicado no mesmo apt do Glove;
   - um AppImage ou um Flatpak para os outros sistemas.
4. **O Glove passa a receber o gcode de fora:** para quem usa o Glove OS, nada muda (o mesmo
   atalho, o mesmo ícone, a mesma Ajuda, as mesmas configurações).
5. **Rodar fora do Glove:** a barra de menus na janela, os diálogos e a moldura, testados num
   GNOME com Wayland.

## Fora do escopo

- Windows e macOS.
- Mudar o nome "Glove Code" ou o comando `gcode`.
- Separar outros apps do Glove (cada um teria a sua proposta).

## Pronto quando

- O repositório novo compila e passa os testes do gcode no CI (os 118 de `glove-code --lib` de
  hoje, ou mais), com o histórico de `crates/code` (`git log` mostra os commits de antes).
- O Glove OS instalado a partir do apt tem o gcode na mesma versão do CI do gcode, e a sessão
  oculta abre o mesmo projeto Java e o mesmo agente do Claude de antes, com as mesmas
  configurações (`~/.config/glove/code/`) e os mesmos ícones.
- O `crates/code` some do repositório `glove`, e nada do `glove` depende do código dele.
- Num GNOME com Wayland (máquina virtual ou outro computador), o gcode abre, edita e salva um
  arquivo, e os menus e os diálogos funcionam.

## Impact

- Um repositório novo no GitHub do usuário.
- `glove`: sai o `crates/code`, e o pacote e o CI recebem o gcode de fora (pelo `.deb`).
- `glove-ui`: recebe o `glove-term`.
- `ROADMAP-GLOVE-OS.md` §3: a regra passa a registrar a exceção aprovada do gcode.
