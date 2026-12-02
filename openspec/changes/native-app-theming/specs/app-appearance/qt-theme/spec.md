# Spec Delta

## Purpose

Faz os apps Qt 5, Qt 6 e KDE terem a cara do visual escolhido no Glove, com controles e
cores de cada visual, e acompanharem a troca de visual.

## ADDED Requirements

### Requirement: Um tema Qt para cada visual
O Glove SHALL ter um tema do Kvantum para cada um dos seis visuais, chamado `Glove-<id>` com
o id do visual, instalado para o usuário ao abrir a sessão e gerado de novo quando a versão
do Glove muda.

#### Scenario: Temas disponíveis ao abrir a sessão
- **WHEN** o usuário abre a sessão do Glove
- **THEN** existem os seis temas `Glove-light`, `Glove-pinstripe`, `Glove-metal`,
  `Glove-graphite`, `Glove-modern` e `Glove-modern-dark` em `~/.config/Kvantum`

### Requirement: Tema Qt com a aparência do visual
Cada tema Qt SHALL desenhar com as cores e as formas do visual correspondente: o fundo das
janelas, o texto, a cor de destaque, a cor de seleção escolhida em Aparência, os botões, as
abas, as listas, os menus e as barras de rolagem.

#### Scenario: Botões no visual Claro
- **GIVEN** o visual escolhido é Claro
- **WHEN** o usuário abre o Kate
- **THEN** os botões aparecem no estilo de gel do Glove, e não no Fusion

#### Scenario: Visual escuro num app Qt
- **GIVEN** o visual escolhido é Moderno Escuro
- **WHEN** o usuário abre o VLC
- **THEN** as janelas e os menus aparecem em cinza-grafite com o texto claro

### Requirement: Apps Qt usam o tema do Glove
Com a opção "Usar a aparência nos apps GTK e Qt" ligada, os apps Qt 5 e Qt 6 abertos na
sessão do Glove SHALL usar o tema `Glove-<id>` do visual escolhido, no lugar do estilo e do
tema Kvantum que estivessem configurados antes.

#### Scenario: App Qt 6 aberto depois da troca
- **GIVEN** o usuário trocou o visual para Listras
- **WHEN** ele abre o Dolphin
- **THEN** o Dolphin abre com o tema `Glove-pinstripe`

#### Scenario: Estilo Qt definido à mão no ambiente
- **GIVEN** o usuário definiu `QT_STYLE_OVERRIDE=Breeze` no próprio ambiente (perfil do shell)
- **WHEN** ele abre um app Qt
- **THEN** o app usa o Breeze, porque a variável dele vale sobre a do Glove

### Requirement: Configuração Qt anterior guardada e devolvida
Na primeira vez que aplicar o tema, o Glove SHALL guardar o tema Kvantum e as cores do
`kdeglobals` que havia antes. Ao desligar a opção, o Glove SHALL devolvê-los, deixar de ligar
o Kvantum nos apps abertos dali em diante e MUST NOT mexer mais neles.

#### Scenario: Desligar a opção
- **GIVEN** antes do Glove o `kdeglobals` tinha o esquema de cores Breeze Dark, e a opção
  está ligada
- **WHEN** o usuário desliga a opção e abre o Kate
- **THEN** o Kate abre com as cores do Breeze Dark e no estilo Qt de antes

### Requirement: Troca de visual nos apps Qt
Quando o visual muda, os apps Qt abertos depois da troca SHALL abrir com o tema novo. Os
apps Qt que já estavam abertos SHALL passar para o claro ou escuro novo se leem o portal (Qt
6.5 ou mais novo); a forma dos controles deles muda quando o app é reaberto.

#### Scenario: App Qt 6 aberto durante a troca
- **GIVEN** um app Qt 6 está aberto no visual Claro
- **WHEN** o usuário escolhe Moderno Escuro
- **THEN** um app aberto depois da troca vem com o tema `Glove-modern-dark`, e o app que já
  estava aberto passa ao escuro ao ser reaberto, se não tiver mudado sozinho

### Requirement: Paleta dos apps KDE
Com a opção ligada, o Glove SHALL escrever no `~/.config/kdeglobals` as cores do visual
escolhido (janelas, botões, seleção, listas, texto), para os apps KDE que leem a paleta dali,
sem apagar as outras configurações do arquivo.

#### Scenario: Cores do visual no kdeglobals
- **GIVEN** o visual escolhido é Grafite
- **WHEN** o usuário abre o Kate
- **THEN** a seleção e os destaques aparecem no cinza do Grafite

#### Scenario: Configurações do KDE preservadas
- **GIVEN** o `kdeglobals` tem outras seções escritas pelo KDE (fontes, atalhos)
- **WHEN** o visual do Glove muda
- **THEN** só as seções de cores mudam, e as outras continuam iguais

### Requirement: Kvantum ausente
Sem o Kvantum instalado, o Glove MUST NOT ligar o estilo Kvantum nos apps Qt, para que eles
não abram com aviso nem com o estilo quebrado; o claro e escuro pelo portal continua valendo.

#### Scenario: Sistema sem o qt-style-kvantum
- **GIVEN** o pacote `qt-style-kvantum` foi removido
- **WHEN** o usuário abre a sessão e um app Qt
- **THEN** o app abre no estilo padrão do Qt, sem erro, seguindo o claro ou escuro do visual
