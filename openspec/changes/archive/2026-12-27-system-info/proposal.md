## Why

O usuário não sabe onde resolver as coisas do hardware. "Mais Informações…" (Sobre Este Computador) abre o
Monitor de Atividade, que não tem nada a ver. O Informações do Sistema (`crates/info`) mostra pouco: em Gráficos,
só o nome da placa e o conector; em Áudio, o nome das placas e o volume como "0.25". Os drivers, os codecs e os
firmwares ficam em outro lugar (Bem-vindo ▸ Drivers, codecs e ferramentas). E o driver NVIDIA do Debian 13 é o
550, sem sincronia explícita. Nesse driver, as páginas do Steam vêm embaralhadas, desligar o VSync de um jogo DXVK
trava a placa ("VK_ERROR_DEVICE_LOST", visto no Stray em 22/12/2026), e as fases 4 e 5 da mudança "games" ficam
desligadas.

## What Changes

O Informações do Sistema vira o lugar do hardware: cada seção mostra o que há e, embaixo, as ações que fazem
sentido para ela. A mudança é feita em fases, cada uma numa versão própria:

1. **Mais informações**: "Mais Informações…" abre o Informações do Sistema. Cada seção ganha os dados que faltam,
   a área de detalhes rola, e entram as seções Monitores, Bluetooth, Entrada, Sensores e Energia.
2. **Ações por seção**: o catálogo do Bem-vindo (driver NVIDIA do Debian, AMD, Wi-Fi, microcódigo, firmwares,
   codecs) vai para um lugar comum. Cada seção mostra os itens dela como "Instalado" ou com "Instalar", pela mesma
   instalação: a senha uma vez, o progresso numa janela própria. O botão "Drivers, Codecs e Ferramentas…" das
   Preferências abre o Informações do Sistema em Gráficos.
3. **O driver NVIDIA mais recente**: em Gráficos, "Usar o driver mais recente da NVIDIA" adiciona o repositório
   apt da NVIDIA certo para a placa, fixa a série que ela suporta e só os pacotes da NVIDIA, e instala com o
   DKMS e a parte de 32 bits. As atualizações vêm pela Atualização de Software. "Voltar ao driver do Debian"
   desfaz tudo. Se a sessão gráfica não abre depois da troca, o Glove volta ao driver anterior sozinho.
4. **O canal do Debian** (mais tarde): em Software, estável ou estável + backports, por pacote.

## Impact

- `crates/info` (as seções, a rolagem, as ações), `crates/about` (o botão), `crates/welcome/src/extras`
  (o catálogo vai para um crate comum), `crates/prefs` (o botão de Atualização de Software).
- glove-ui: `OutputsInfo` ganha `explicit_sync` (o compositor escreve; o Informações do Sistema lê).
- A fase 3 instala pacotes de fora do Debian (repositório da NVIDIA) e mexe no driver de vídeo: precisa da
  proteção contra tela preta antes de ir para a ISO.
- BSD: a fase 1 mantém as seções do BSD como estão (o BSD está congelado). As ações não aparecem no BSD.
