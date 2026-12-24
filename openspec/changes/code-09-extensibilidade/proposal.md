## Why

O usuário (24/12/2026) quer estudar se o Glove Code pode ser extensível como o Emacs: o próprio
editor mudado por código do usuário (comandos novos, atalhos, painéis, o comportamento ao salvar ou
ao digitar), não só pelas extensões do Zed (linguagens, temas, servidores, trechos), que já valem
desde a 0.15.222. **É um estudo: a decisão de fazer (e como) fica para depois.**

## What Changes

Só um estudo, com um relatório e um protótipo pequeno, sem mudar o gcode que o usuário usa:

1. **O que o Emacs dá e o que vale a pena:** comandos do usuário com nome (na paleta, com atalho),
   ganchos (ao abrir, salvar, digitar, trocar de aba), mexer no texto e nas seleções, painéis e
   janelinhas próprias, o "init" do usuário recarregado sem reiniciar, avaliar código ao vivo, e o
   próprio editor escrito na linguagem da extensão (até onde ir).
2. **A linguagem:** comparar, pelo custo no Glove (tamanho, velocidade, segurança, quem já sabe):
   - WebAssembly pelo wasmtime, que o gcode já roda para as extensões do Zed (qualquer linguagem
     que compile para wasm; uma interface WIT do Glove ao lado da do Zed);
   - uma linguagem embutida: Lua (mlua), Rhai ou Steel (um Scheme em Rust, o mais perto do Emacs);
   - um processo à parte falando JSON-RPC (como os servidores das linguagens).
3. **A API:** o que a extensão enxerga (documentos, abas, seleções, comandos, atalhos, o terminal,
   os servidores, a interface pelo kit glove-ui) e o que nunca (a senha, o resto do sistema sem
   permissão). Tudo desenhado pela GPU pelo glove-ui: a extensão descreve a interface, não pinta.
4. **Os limites:** a extensão não trava o editor (tempo e memória limitados, numa thread), não
   pinta na CPU, e uma extensão quebrada não impede o gcode de abrir.
5. **O relatório:** o que fazer, em que ordem, e o custo, para o usuário decidir.

## Impact

- Nenhum no gcode até a decisão; o estudo fica em `openspec/changes/code-09-extensibilidade/`.
