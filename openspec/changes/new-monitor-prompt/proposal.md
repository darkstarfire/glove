## Why

Conectar um monitor hoje não pergunta nada (23/12/2026): o Glove liga o monitor no lado que está nas
Preferências ▸ Monitores ("Os outros ficam": à direita, à esquerda ou abaixo), o mesmo lado para todos, e o
principal é o que já era. Quem liga um monitor novo quer dizer na hora onde ele está na mesa, se fica acima,
e se ele passa a ser o principal.

## What Changes

1. **Cada monitor com o seu lugar**: além do principal, cada monitor guarda o lado dele em relação ao
   principal: à direita, à esquerda, acima ou abaixo (acima é novo). Vários do mesmo lado ficam um depois do
   outro, para fora.
2. **A pergunta ao conectar um monitor novo**: uma janela própria (no monitor principal) mostra os dois
   monitores e pergunta:
   - onde o novo fica: à direita, à esquerda, acima ou abaixo do principal;
   - ou se ele espelha o principal;
   - "Usar este monitor como principal": então a pergunta vira onde o que era o principal fica em relação
     a ele.
   Enquanto a janela está aberta, o monitor já está ligado no lado escolhido (a mesa muda na hora).
   OK guarda; Cancelar volta ao que estava antes.
3. **Monitor novo é o que o Glove ainda não viu**: pelo EDID (fabricante, modelo e número de série), ou pelo
   conector quando o monitor não diz. Um monitor que já respondeu volta para o lugar dele sem perguntar. Na
   primeira sessão com esta versão, os monitores já conectados contam como vistos.
4. As Preferências ▸ Monitores mostram o lado de cada monitor (com acima) e o principal, para mudar depois.

## Impact

- glove-ui `config`: `OtherMonitor.side`, `Monitor.seen` (os monitores já vistos).
- `crates/compositor/src/udev.rs`: o EDID de cada conector, o lugar de cada monitor (`place_extra`), e a
  pergunta (abre `glove-prefs --new-monitor CONECTOR`) ao conectar um monitor não visto.
- `crates/prefs`: a janela da pergunta e o lado de cada monitor no painel Monitores.
- Ajuda (pt e en): Monitores.
