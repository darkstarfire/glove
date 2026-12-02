# Spec Delta

## Purpose

Faz os apps GTK 3 e GTK 4 terem a cara do visual escolhido no Glove (cores, botões, abas,
listas, menus e barras de rolagem) e trocarem de visual junto com o sistema.

## ADDED Requirements

### Requirement: Um tema GTK 3 para cada visual
O Glove SHALL ter um tema GTK 3 para cada um dos seis visuais (Claro, Listras, Metal,
Grafite, Moderno Claro, Moderno Escuro), chamado `Glove-<id>` com o id do visual (`light`,
`pinstripe`, `metal`, `graphite`, `modern`, `modern-dark`), instalado para o usuário ao
abrir a sessão.

#### Scenario: Temas disponíveis ao abrir a sessão
- **WHEN** o usuário abre a sessão do Glove
- **THEN** existem os seis temas `Glove-light`, `Glove-pinstripe`, `Glove-metal`,
  `Glove-graphite`, `Glove-modern` e `Glove-modern-dark` em `~/.local/share/themes`

#### Scenario: Tema de uma versão anterior do Glove
- **GIVEN** os temas `Glove-*` foram gerados por uma versão anterior do Glove
- **WHEN** o usuário abre a sessão com a versão nova
- **THEN** os temas são gerados de novo com os desenhos da versão nova

### Requirement: Tema GTK 3 com a aparência do visual
Cada tema GTK 3 SHALL desenhar com as cores e as formas do visual correspondente: a cor de
fundo das janelas, o texto, a cor de destaque, a cor de seleção escolhida em Aparência, os
botões, as abas, as listas, os menus e as barras de rolagem.

#### Scenario: Botão padrão no visual Claro
- **GIVEN** o visual escolhido é Claro
- **WHEN** um app GTK 3 mostra um diálogo com botão padrão
- **THEN** o botão padrão aparece no gel azul do Glove, e não no estilo do Adwaita

#### Scenario: Visual escuro
- **GIVEN** o visual escolhido é Moderno Escuro
- **WHEN** o usuário abre o GIMP
- **THEN** as janelas, os painéis e os menus aparecem em cinza-grafite com o texto claro

#### Scenario: Cor de seleção
- **GIVEN** a cor de seleção escolhida em Aparência é Verde
- **WHEN** o usuário seleciona um texto num app GTK 3
- **THEN** o fundo da seleção é o verde do Glove

### Requirement: Opção de usar a aparência nos apps
As Preferências ▸ Aparência SHALL ter a opção "Usar a aparência nos apps GTK e Qt", ligada por
padrão. Ela vale para os temas GTK e Qt; o claro e escuro e a cor de destaque pelo portal
valem sempre.

#### Scenario: Instalação nova
- **WHEN** o usuário abre as Preferências ▸ Aparência pela primeira vez
- **THEN** a opção "Usar a aparência nos apps GTK e Qt" está ligada

#### Scenario: Atualização de uma versão sem a opção
- **GIVEN** o usuário atualizou de uma versão do Glove que não tinha essa opção
- **WHEN** ele abre a sessão
- **THEN** a opção está ligada, e os apps passam a usar o tema do visual

### Requirement: Tema GTK 3 segue o visual escolhido
Com a opção ligada, o Glove SHALL fazer os apps GTK 3 usarem o tema `Glove-<id>` do visual
escolhido, ao abrir a sessão e sempre que o visual mudar, no lugar de qualquer tema GTK que
estivesse configurado antes.

#### Scenario: Tema de outro ambiente no sistema
- **GIVEN** o GTK estava configurado com o tema `Mint-Y-Dark-Blue`, deixado por outro ambiente
- **WHEN** o usuário abre a sessão do Glove com a opção ligada
- **THEN** os apps GTK 3 passam a usar o tema do visual escolhido

#### Scenario: App aberto depois da troca
- **GIVEN** o usuário trocou o visual para Grafite
- **WHEN** ele abre o LibreOffice
- **THEN** o LibreOffice abre com o tema `Glove-graphite`

#### Scenario: App aberto durante a troca
- **GIVEN** o GIMP está aberto no visual Claro
- **WHEN** o usuário escolhe Moderno Escuro nas Preferências
- **THEN** o GIMP passa para o tema `Glove-modern-dark` em até 2 segundos, sem ser reaberto

### Requirement: Configuração anterior guardada e devolvida
Na primeira vez que aplicar o tema, o Glove SHALL guardar a configuração GTK que havia antes
(o tema e o claro/escuro do GSettings e do `settings.ini`). Quando o usuário desligar a opção,
o Glove SHALL devolver essa configuração e MUST NOT mexer mais no tema GTK.

#### Scenario: Desligar a opção
- **GIVEN** antes do Glove o tema GTK era `Mint-Y-Dark-Blue`, e a opção está ligada
- **WHEN** o usuário desliga "Usar a aparência nos apps GTK e Qt"
- **THEN** o tema GTK volta a ser `Mint-Y-Dark-Blue`

#### Scenario: Opção desligada e troca de visual
- **GIVEN** a opção está desligada
- **WHEN** o usuário troca o visual do Glove
- **THEN** o tema GTK dos apps não muda

### Requirement: Cores do visual nos apps GTK 4
Com a opção ligada, o Glove SHALL aplicar aos apps GTK 4/libadwaita a cor de destaque do visual
escolhido, sem mudar a forma dos controles, que o libadwaita não deixa trocar. O fundo, o texto e
as seleções SHALL vir só do claro/escuro do portal, e nunca de cores fixas no `gtk.css` do GTK 4:
o GTK 4 lê esse arquivo uma vez, ao abrir o app, e uma cor fixa ali deixaria um app aberto metade
claro e metade escuro depois da troca.

#### Scenario: App GTK 4 aberto depois da troca
- **GIVEN** o visual escolhido é Grafite
- **WHEN** o usuário abre o Editor de Texto do GNOME
- **THEN** os botões de destaque e as seleções aparecem no cinza do Grafite

#### Scenario: App GTK 4 aberto durante a troca de claro para escuro
- **GIVEN** a Calculadora do GNOME está aberta no visual Claro
- **WHEN** o usuário escolhe Moderno Escuro
- **THEN** a janela inteira fica escura (cabeçalho, visor e teclado), sem partes claras

#### Scenario: Estilo GTK 4 do usuário
- **GIVEN** o usuário tem um `~/.config/gtk-4.0/gtk.css` com regras escritas por ele
- **WHEN** o visual do Glove muda
- **THEN** as regras dele continuam no arquivo, e só o trecho do Glove muda

### Requirement: Apps GTK pelo XWayland
Com a opção ligada, os apps GTK 3 que rodam pelo XWayland SHALL abrir com o tema do visual escolhido.

#### Scenario: App GTK 3 forçado para X11
- **GIVEN** o visual escolhido é Metal
- **WHEN** o usuário abre um app GTK 3 com `GDK_BACKEND=x11`
- **THEN** o app abre com o tema `Glove-metal`
