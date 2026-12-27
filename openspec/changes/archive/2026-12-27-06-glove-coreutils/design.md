# Design: Evoluir as ferramentas de linha de comando do Glove


## Estratégia

Preferir reutilizar projetos maduros como uutils/coreutils quando cobrirem os requisitos. O repositório `glove-coreutils` deve conter apenas ferramentas próprias, integração, patches necessários ou seleção/empacotamento — não um fork de tudo sem necessidade.

## Compatibilidade

Avaliar opções curtas/longas, comportamento de stdin/stdout/stderr, códigos de saída, sinais, permissões, symlinks, hardlinks, ACLs, atributos estendidos, locale, nomes de arquivo não UTF-8 e peculiaridades GNU/Linux.

## Implantação

- Criar matriz de utilitários usados em boot, instalação, build e runtime.
- Classificar por criticidade e compatibilidade.
- Executar testes diferenciais contra a implementação atual.
- Introduzir substituições em ambiente de teste.
- Manter fallback e documentação de diferenças.

## Não objetivos

- Não reescrever todo GNU userland.
- Não substituir shell, libc, compiler toolchain ou bibliotecas do sistema nesta change.
- Não presumir que Rust elimina bugs ou vulnerabilidades automaticamente.
