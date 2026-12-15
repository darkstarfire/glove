# window-tiling Specification

## Purpose

Comandos que posicionam e dimensionam a janela em uso na área útil do monitor, pelo teclado ou pela
Busca Rápida.

## Requirements

### Requirement: Posições e tamanhos

O Glove SHALL oferecer os comandos: Metade Esquerda, Direita, de Cima e de Baixo; os quatro Quartos;
Primeiro, Central e Último Terço; Primeiros e Últimos Dois Terços; Maximizar; Quase Maximizar (90%
centralizado); Centralizar; Maximizar Altura; Maximizar Largura; Maior e Menor (5% da tela); Mover
para o Próximo e para o Monitor Anterior; e Restaurar. A área útil MUST excluir a barra de menus e o
Dock quando ele não se esconde. Uma janela com tamanho mínimo maior que o pedido SHALL ficar no
mínimo dela, alinhada à borda pedida, sem sair da tela.

#### Scenario: Metade esquerda
- **WHEN** a área útil é 1280×740 a partir de (0, 22) e o usuário escolhe Metade Esquerda
- **THEN** a janela ocupa (0, 22) com 640×740

#### Scenario: Restaurar
- **WHEN** a janela foi posta na Metade Esquerda e depois em Maximizar, e o usuário escolhe Restaurar
- **THEN** ela volta à posição e ao tamanho de antes do primeiro comando

### Requirement: Atalhos, Busca e preferências

Cada comando SHALL aparecer na Busca Rápida e SHALL aceitar um atalho em Preferências ▸ Teclado ▸
Atalhos; de fábrica MUST vir sem atalho, exceto os que não colidem com atalhos existentes. As
Preferências SHALL ter a folga entre janelas (0 a 64 pt, de 2 em 2; 0 de fábrica) e a opção de
alternar ½ → ⅓ → ⅔ ao repetir o comando de metade.

#### Scenario: Folga
- **WHEN** a folga é 8 pt e o usuário escolhe Metade Esquerda e Metade Direita em duas janelas
- **THEN** há 8 pt entre as duas janelas e 8 pt até as bordas da área útil

### Requirement: Metas de pronto

A geometria de todos os comandos SHALL ter teste de unidade com a área útil de um e de dois monitores.
A janela SHALL deslizar até o lugar novo em cerca de 180 ms, esticada pela GPU (o mesmo vale para o
zoom da janela); com "Reduzir efeitos" a mudança MUST ser direta. O quadro SHALL ficar abaixo de
16,7 ms na bateria de desempenho.

#### Scenario: Testes de geometria
- **WHEN** os testes de unidade rodam
- **THEN** cada comando da lista tem ao menos um caso e todos passam
