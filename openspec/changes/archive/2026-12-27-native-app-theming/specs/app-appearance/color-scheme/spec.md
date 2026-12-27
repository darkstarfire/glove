# Spec Delta

## Purpose

Faz os apps de fora do Glove saberem se o visual escolhido é claro ou escuro e qual é a cor
de destaque, pelo canal padrão do Linux, para que eles se ajustem sozinhos e na hora.

## ADDED Requirements

### Requirement: Claro ou escuro publicado para os apps
O Glove SHALL publicar pelo portal do sistema, na chave `color-scheme` de
`org.freedesktop.appearance`, o valor "prefere escuro" quando o visual escolhido for o
Moderno Escuro, e "prefere claro" nos outros cinco visuais.

#### Scenario: Visual escuro
- **GIVEN** o visual escolhido nas Preferências é Moderno Escuro
- **WHEN** um app pergunta ao portal pela chave `color-scheme`
- **THEN** a resposta é 1 (prefere escuro)

#### Scenario: Visual clássico
- **GIVEN** o visual escolhido é Listras
- **WHEN** um app pergunta ao portal pela chave `color-scheme`
- **THEN** a resposta é 2 (prefere claro)

### Requirement: Cor de destaque publicada para os apps
O Glove SHALL publicar na chave `accent-color` de `org.freedesktop.appearance` a cor de
destaque do visual escolhido (o azul dos botões, ou o cinza no Grafite), como valores de 0 a 1
para vermelho, verde e azul.

#### Scenario: Grafite
- **GIVEN** o visual escolhido é Grafite
- **WHEN** um app pergunta ao portal pela chave `accent-color`
- **THEN** a resposta é o cinza de destaque do Grafite, e não o azul

#### Scenario: Visual com destaque azul
- **GIVEN** o visual escolhido é Claro
- **WHEN** um app pergunta ao portal pela chave `accent-color`
- **THEN** a resposta é o azul de destaque do Glove

### Requirement: Troca imediata nos apps abertos
Quando o usuário troca o visual nas Preferências, o Glove SHALL avisar os apps pelo sinal
`SettingChanged` do portal, para cada chave cujo valor mudou, em até 2 segundos depois de as
Preferências salvarem.

#### Scenario: De claro para escuro com um app GTK 4 aberto
- **GIVEN** a Calculadora do GNOME (GTK 4/libadwaita) está aberta no visual Claro
- **WHEN** o usuário escolhe Moderno Escuro nas Preferências
- **THEN** a Calculadora fica escura em até 2 segundos, sem ser reaberta

#### Scenario: Troca que não muda o claro/escuro
- **GIVEN** o visual escolhido é Claro
- **WHEN** o usuário escolhe Listras
- **THEN** o portal não emite `SettingChanged` para `color-scheme`, mas emite para as chaves
  que mudaram

### Requirement: Contraste publicado para os apps
O Glove SHALL publicar na chave `contrast` de `org.freedesktop.appearance` o valor 0 (sem
contraste alto) enquanto não houver opção de contraste alto nas Preferências.

#### Scenario: Pergunta pelo contraste
- **WHEN** um app pergunta ao portal pela chave `contrast`
- **THEN** a resposta é 0

### Requirement: Mesma resposta para quem lê o GSettings
Com a opção "Usar a aparência nos apps GTK e Qt" ligada, o Glove SHALL manter as chaves
`color-scheme` e `accent-color` de `org.gnome.desktop.interface` coerentes com o visual
escolhido, para os apps que leem o GSettings direto em vez do portal. Desligada, elas voltam
ao que eram antes. Como essa `accent-color` só aceita nomes, vale o nome mais
próximo da cor de destaque.

#### Scenario: App que lê o GSettings
- **GIVEN** a opção está ligada e o visual escolhido é Moderno Escuro
- **WHEN** se lê `gsettings get org.gnome.desktop.interface color-scheme`
- **THEN** o valor é `prefer-dark`

#### Scenario: Cor de destaque por nome
- **GIVEN** a opção está ligada e o visual escolhido é Grafite
- **WHEN** se lê `gsettings get org.gnome.desktop.interface accent-color`
- **THEN** o valor é `slate`
