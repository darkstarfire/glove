# Glove OS — plano diretor de evolução

**Status:** visão futura / planejamento, não autorização para implementação imediata  
**Projeto:** https://github.com/fabioaacarneiro/glove  
**Idioma de referência:** português  
**Implementações de sistema previstas:** Rust, salvo justificativa técnica documentada

## 1. Visão

Evoluir o Glove gradualmente de uma distribuição Linux com ambiente gráfico próprio para uma plataforma de sistema operacional com identidade, ferramentas e componentes de userspace próprios, mantendo o kernel Linux, seus drivers e o ecossistema de hardware como fundação.

O objetivo não é criar um kernel novo nem reimplementar indiscriminadamente o ecossistema GNU/Linux. O objetivo é controlar progressivamente as camadas de integração, inicialização, serviços, dispositivos, instalação, atualização e ferramentas do Glove, mantendo compatibilidade com aplicações Linux sempre que viável.

## 2. Princípios que não devem ser perdidos

1. **Linux como fundação:** preservar kernel Linux, drivers, firmware, DRM/KMS, Mesa, ALSA, subsistemas de rede e filesystems maduros.
2. **Evolução incremental:** substituir um componente por vez, com fallback e possibilidade de reversão.
3. **Compatibilidade primeiro:** não quebrar aplicações Linux, ferramentas administrativas, scripts, D-Bus, PAM, portais, XWayland ou interfaces amplamente utilizadas sem uma razão forte.
4. **Rust como preferência, não dogma:** usar Rust para componentes novos quando fizer sentido; manter ou integrar componentes maduros quando reescrevê-los não trouxer benefício suficiente.
5. **Integração antes da independência:** cada componente novo deve integrar-se ao sistema existente antes de assumir responsabilidade exclusiva.
6. **Segurança e recuperação:** boot, atualização, permissões e serviços precisam ter comportamento previsível, logs úteis e recuperação testável.
7. **Medição:** desempenho, consumo, tempo de boot e confiabilidade devem ser medidos; não presumir que uma reimplementação em Rust será automaticamente melhor.
8. **Escopo controlado:** uma change OpenSpec por capacidade/etapa; não executar todo o roadmap em uma única implementação.

## 3. Estado e limites conhecidos do projeto

O repositório principal `glove` já contém o compositor/ambiente, os aplicativos e a integração/distribuição. `glove-ui` já é um repositório separado, integrado ao projeto principal como submódulo.

O README público descreve, entre outros pontos, o Glove OS atualmente baseado em Debian 13; compositor Wayland próprio com Smithay; biblioteca gráfica em `glove-ui`; aplicativos mantidos no repositório `glove` e distribuídos em um executável compartilhado; login próprio sobre greetd; integração com componentes Linux existentes; e uso de ferramentas de distribuição como APT/Flatpak. Esses fatos são contexto inicial, não substituem a inspeção do código atual.

**Não mover os aplicativos para outro repositório como parte deste plano.** Eles permanecem em `glove` até que exista uma razão concreta, proposta e aprovada para separá-los.

**Exceção aprovada (27/12/2026): o Glove Code** vai para um repositório próprio (feito em 27/12/2026: github.com/fabioaacarneiro/glove-code, com as propostas do editor em `openspec/` lá): ele passa a ser um produto para qualquer Linux com Wayland, e os modos Código e Dividido da tela em XML vão nascer nele.

**Exceção aprovada (27/12/2026): o Glove Forms** (`gforms`, antes "glove-telas"): o desenhador de telas em XML e o front com backend em qualquer linguagem. Vai para um repositório próprio, `glove-forms`, com a mesma mecânica do Glove Code; o formato e o carregador ficam no glove-ui. A proposta está em `openspec/changes/glove-forms`.

**Decisão (27/12/2026): os apps do Glove viram projetos separados, feitos com o gcode.** Depois que o RAD (Glove Forms) estiver pronto, cada app nativo vira um projeto próprio, criado pelo Novo Projeto do gcode (App do Glove / App com Glove Forms): Arquivos, Preferências, Visualizador, Terminal etc.
- **Como cada projeto se monta:** um repositório próprio, como o glove-code, com o glove-ui como dependência, as telas em `.gform` onde couber, e o `.deb` pelo CI. A versão de cada app entra no Glove OS como a do gcode.
- **Por que:**
  - fica organizado;
  - qualquer pessoa, com ou sem IA, baixa o projeto, abre no gcode e mexe só no que precisa;
  - é a validação da própria ferramenta: o gcode é a ferramenta que desenvolve os apps nativos do Glove, e o que faltar nele para isso aparece cedo.
- **Ordem:** só depois do RAD; um app por vez. O multicall `glove-apps` sai aos poucos, sem quebrar os atalhos, as associações nem a atualização.

**Não fundir `glove` e `glove-ui`.** A separação atual deve ser preservada.

### 3.1 Estado verificado (Fase 0, 12/12/2026, Glove OS 0.15.103)

O inventário completo, com evidência no código, está em `docs/ARCHITECTURE.md`. Em resumo:

- **O Glove não substitui hoje nenhum serviço de sistema.** Os serviços continuam sendo os do Debian 13:
  - systemd como PID 1, com logind;
  - udev, D-Bus, PAM, greetd e polkit;
  - UDisks2, NetworkManager, PipeWire, BlueZ e CUPS;
  - APT e Flatpak;
  - GRUB, initramfs-tools e Plymouth.
- **Funções de sessão que já são do Glove:**
  - o compositor;
  - a interface da tela de login, sobre greetd;
  - notificações e bandeja (servidores D-Bus no compositor);
  - o backend de portal (FileChooser e Settings);
  - o agente polkit;
  - o autostart XDG;
  - a ação da tampa, com trava do logind;
  - a leitura da bateria por sysfs;
  - os logs da sessão, gravados em arquivo.
- **Funções de distro que já são do Glove:**
  - o instalador próprio;
  - a ISO, gerada por live-build;
  - os pacotes `.deb`, montados por script;
  - o repositório APT assinado no GitHub Pages;
  - o verificador de atualizações.
- **Lacunas que pesam nas fases seguintes:**
  - não há Secure Boot;
  - não há rollback nem entrada de recuperação;
  - o repositório não guarda as versões anteriores;
  - os apps pedem privilégio por `sudo -S`, e não por polkit;
  - o GRUB é configurado em três lugares.

## 4. Organização de repositórios pretendida

| Repositório | Responsabilidade pretendida |
|---|---|
| `glove` | Produto integrado: desktop, aplicativos, configuração da distribuição, empacotamento e geração da ISO |
| `glove-ui` | Biblioteca gráfica compartilhada pelos aplicativos |
| `glove-system` | Documentação arquitetural, contratos, bibliotecas/protocolos comuns e integração entre componentes, se a necessidade justificar código próprio |
| `glove-init` | PID 1, supervisão de serviços, dependências, estados, desligamento e recuperação |
| `glove-boot` | Ferramentas e integração de boot UEFI, seleção de entradas, carregamento e recuperação |
| `glove-device` | Descoberta, representação e eventos de dispositivos, integrando-se ao ecossistema Linux |
| `glove-packages` | Futuro gerenciamento de pacotes/repositórios e integração de instalação/atualização |
| `glove-coreutils` | Ferramentas de linha de comando próprias ou adaptadas, com compatibilidade Unix/Linux |

Essa tabela é um destino possível, não uma exigência para criar todos os repositórios imediatamente. Um componente só deve ser extraído quando tiver fronteiras, API, testes, ciclo de release e consumidor definidos.

## 5. Fases e dependências

### Fase 0 — arquitetura e inventário
Change: `01-define-glove-system-architecture`

- Inventariar o que o Glove já implementa e o que delega ao Debian/systemd/udev/greetd/Plymouth/GRUB/APT/Flatpak.
- Definir limites de responsabilidade, interfaces, segurança, compatibilidade, estratégia de testes e política de versionamento.
- Registrar decisões arquiteturais e critérios para criar novos repositórios.
- Não implementar um novo init, bootloader ou gerenciador de pacotes nesta fase.

### Fase 1 — Glove Init
Change: `02-glove-init`

- Desenvolver um init system próprio em Rust somente após a arquitetura estar aprovada.
- Começar em ambiente de laboratório/VM e em modo não padrão; não substituir o PID 1 do sistema de desenvolvimento.
- Definir supervisão, dependências, sinais, logs, timeouts, falhas e desligamento.
- Planejar compatibilidade/interoperabilidade com serviços e interfaces Linux existentes.
- Migração exclusiva somente após testes de recuperação e compatibilidade.

### Fase 2 — Glove Boot
Change: `03-glove-boot`

- Tratar separadamente boot manager, bootloader, firmware UEFI, kernel, initramfs e política de assinatura.
- Começar integrando componentes maduros (por exemplo, GRUB ou systemd-boot e UKI quando apropriado).
- Só escrever um bootloader próprio se houver requisito concreto que não possa ser atendido de forma segura por componentes existentes.
- Preservar fallback, entradas de recuperação e inicialização de outros sistemas operacionais.

### Fase 3 — Glove Device
Change: `04-glove-device`

- Criar camada de integração/abstração própria somente onde agregar valor.
- Reutilizar kernel uevents, sysfs, devtmpfs, udev/libudev e D-Bus quando apropriado.
- Não assumir responsabilidade por drivers de kernel nem duplicar a descoberta de hardware sem necessidade.
- Garantir permissões, hotplug, ordenação de eventos e comportamento em falhas.

### Fase 4 — Glove Packages
Change: `05-glove-packages`

- Primeiro definir formato, repositórios, metadados, assinatura, dependências, transações, rollback e integração com a ISO.
- APT/dpkg e Flatpak continuam suportados enquanto forem necessários.
- Um frontend ou serviço próprio pode coexistir com APT/dpkg; não criar um formato incompatível sem justificativa.
- Não remover o gerenciador atual antes de existir cobertura funcional e caminho de migração.

### Fase 5 — Glove Coreutils
Change: `06-glove-coreutils`

- Adotar ferramentas Rust existentes, como uutils, quando atenderem aos requisitos.
- Implementar ferramentas próprias apenas quando houver lacuna real ou integração Glove específica.
- Compatibilidade de argumentos, códigos de saída, sinais, permissões, links, locale e scripts é requisito central.
- Não substituir todo o userland de uma vez.

### Fase 6 — integração e independência da base
Esta fase futura só deve ser proposta depois das fases anteriores estarem maduras.

- Automatizar a construção de uma imagem Glove reproduzível a partir de componentes selecionados.
- Reduzir dependência operacional da distribuição-base sem abandonar automaticamente os pacotes, drivers e bibliotecas Linux.
- Definir política de atualizações, suporte, segurança, releases e recuperação.
- Manter compatibilidade com aplicações Linux como objetivo de produto.

## 6. Regras para Claude Code e agentes

Ao trabalhar neste roadmap:

- Não implementar nada apenas porque o documento existe.
- Implementar somente a change e o escopo explicitamente solicitados pelo mantenedor.
- Antes de codificar, inspecionar o código, branches, submódulos, scripts, CI, documentação e OpenSpecs atuais.
- Não presumir que o README representa integralmente o estado atual.
- Não criar repositórios remotos, publicar releases, alterar configurações de boot da máquina host ou executar comandos destrutivos sem autorização explícita.
- Não substituir systemd, udev, GRUB, APT, PAM, D-Bus ou componentes existentes em uma única etapa.
- Não introduzir um segundo gerenciador de serviços ou de dispositivos sem definir claramente coexistência e autoridade.
- Documentar decisões, alternativas descartadas, riscos, compatibilidade e plano de rollback.
- Preferir protótipos em VM, QEMU e testes automatizados antes de qualquer teste em hardware principal.
- Manter o sistema inicializável e recuperável em todas as etapas.
- Atualizar os artefatos OpenSpec quando a implementação revelar diferenças relevantes.

## 7. Critérios gerais de aceitação

Uma etapa só pode ser considerada concluída quando:

- os requisitos e cenários da spec forem atendidos;
- os testes automatizados relevantes passarem;
- houver instruções de build, execução, configuração e recuperação;
- as interfaces públicas estiverem documentadas e versionadas;
- o comportamento em falha estiver testado;
- a compatibilidade declarada estiver verificada;
- houver evidência de que o sistema anterior continua recuperável;
- a integração com `glove` estiver documentada, sem acoplamento acidental.

## 8. Como escolher a próxima implementação

A Fase 0 está feita: veja `docs/ARCHITECTURE.md`, a spec `openspec/specs/glove-system-architecture/spec.md` e a change arquivada `2026-12-12-01-define-glove-system-architecture`.

**Em espera (decisão do mantenedor, 12/12/2026):** a migração e a implementação dos pacotes Glove, e as demais fases, só começam depois de resolvidos os problemas de desempenho e os defeitos que o Glove OS ainda tem.

O inventário sugere ajustes na ordem padrão. São propostas, e o mantenedor decide antes de iniciar a próxima change (detalhes na §11 do documento):

1. **Consolidação antes do init, sem trocar nenhum dono.** Inclui:
   - privilégio dos apps por polkit, no lugar de `sudo -S`;
   - um caminho só de instalação do login;
   - logs no journald;
   - sessão como unidades de usuário do systemd.
2. **A parte de empacotamento de `05-glove-packages` antes de `03-glove-boot`.** Inclui `debian/` de verdade, repositório com histórico e versões fixas. Isso é pré-requisito de rollback e de recuperação.
3. **`03-glove-boot` começa por Secure Boot com shim e GRUB assinado do Debian, e por uma entrada de recuperação.**
4. **`04-glove-device` como biblioteca, não como serviço.**
5. **`06-glove-coreutils` usa a lista de programas externos (§6 do documento) como corpus de compatibilidade.**
6. **`02-glove-init` em QEMU, depois dos itens acima.**

Nenhuma reescrita de componentes de sistema está autorizada por este roteiro.
