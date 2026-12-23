## 1. O lugar de cada monitor
- [x] 1.1 `OtherMonitor.side` (right, left, above, below; vazio = o `side` geral) e `Monitor.seen`.
- [x] 1.2 `place_extra` com o lado de cada monitor e "acima"; testes.
- [x] 1.3 O EDID de cada conector (fabricante, modelo, série, nome) em `Connected` e no glove-outputs.

## 2. A pergunta
- [x] 2.1 Ao conectar (e ao iniciar a sessão), um monitor fora de `seen` abre `glove-prefs --new-monitor X`;
      na primeira vez com esta versão, os conectados entram em `seen` sem perguntar.
- [x] 2.2 A janela: o desenho dos monitores, o lado, Espelhar, "Usar este monitor como principal"; muda na hora;
      OK guarda e marca visto; Cancelar volta ao que estava e marca visto.
- [x] 2.3 Preferências ▸ Monitores: o lado do monitor escolhido (com acima) e "Usar como principal".

## 3. Fim
- [x] 3.1 Testes na sessão oculta (o conector simulado), Ajuda pt e en, versão.
