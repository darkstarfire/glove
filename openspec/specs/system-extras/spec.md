# system-extras Specification

## Purpose

TBD - created by archiving change system-extras-setup. Update Purpose after archive.

## Requirements

### Requirement: Etapas de recursos extras no assistente

O assistente de primeiro uso SHALL ter, antes de "Tudo pronto", a etapa "Drivers e codecs" e a etapa "Desenvolvimento". Cada opção SHALL ser uma caixa de marcar com um nome e uma frase que diga o que ela instala. Nada SHALL vir marcado de fábrica, exceto o que o hardware pede (firmware e driver das placas achadas), que vem marcado quando os repositórios de terceiros são escolhidos.

#### Scenario: Primeiro uso num computador com placa NVIDIA
- **WHEN** a pessoa chega à etapa "Drivers e codecs" num Debian com uma placa de vídeo NVIDIA
- **THEN** aparecem "Repositórios de drivers e firmwares de terceiros", "Driver de vídeo da NVIDIA", os firmwares das outras placas achadas e "Codecs de áudio e vídeo"
- **AND** marcar o driver da NVIDIA marca junto os repositórios de terceiros, e desmarcar os repositórios desmarca o driver

#### Scenario: Computador sem a placa
- **WHEN** o computador não tem placa NVIDIA
- **THEN** a opção do driver da NVIDIA não aparece

#### Scenario: Já instalado
- **WHEN** um pacote de uma opção já está instalado
- **THEN** a caixa aparece marcada, desabilitada, com "Instalado"

### Requirement: Desenvolvimento

A etapa "Desenvolvimento" SHALL oferecer "Ferramentas de compilação, Git e SSH", uma caixa por linguagem (Python, Node.js, PHP, Java, Go, Ruby) e "Quer instalar a suíte de desenvolvimento do Glove e do Rust?". A suíte SHALL instalar o `rustup` com o Rust estável e as bibliotecas de compilação do Glove, com o Rust na pasta pessoal da pessoa, não como administrador.

#### Scenario: Marcar a suíte
- **WHEN** a pessoa marca a suíte do Glove e do Rust
- **THEN** a caixa das ferramentas de compilação fica marcada junto
- **AND** ao fim, `cargo` e `rustc` funcionam num Terminal novo, sem senha

### Requirement: Instalar com uma senha só

A etapa "Instalando" SHALL pedir a senha de administrador uma vez, pela janela de senha do sistema, e rodar tudo o que foi marcado: primeiro os repositórios, depois a lista de pacotes do sistema, depois o Rust da pessoa. Ela SHALL mostrar o andamento, o resultado de cada parte e, se algo falhar, a última mensagem do erro e o botão "Tentar de Novo". A senha MUST ir só para a entrada do `sudo`, nunca para a linha de comando nem para arquivos.

#### Scenario: Sem rede
- **WHEN** o computador está sem internet na hora de instalar
- **THEN** a parte que falhou aparece com o erro e "Tentar de Novo", e o resto da configuração do assistente vale normalmente

#### Scenario: Nada marcado
- **WHEN** a pessoa continua sem marcar nada
- **THEN** o assistente vai direto para "Tudo pronto", sem pedir senha

### Requirement: Repositórios de terceiros com segurança

Ligar os repositórios de terceiros SHALL acrescentar só os componentes que faltam (`contrib`, `non-free`, `non-free-firmware` no Debian; `restricted` e `multiverse` no Ubuntu) às linhas do repositório oficial, guardando antes uma cópia do arquivo ao lado dele, sem mexer em outras linhas nem em repositórios de terceiros já presentes. Fazer de novo MUST não mudar nada.

#### Scenario: Debian com deb822
- **WHEN** `/etc/apt/sources.list.d/debian.sources` tem `Components: main`
- **THEN** depois fica `Components: main contrib non-free non-free-firmware`, e há uma cópia `.glove-bak` do original

### Requirement: Abrir depois pelas Preferências

Preferências ▸ Atualização de Software SHALL ter o botão "Drivers, Codecs e Ferramentas…", que abre `glove-welcome --extras`: as duas etapas e a de instalação, sem as outras etapas do assistente.

#### Scenario: Depois da instalação
- **WHEN** a pessoa clica no botão
- **THEN** abre a janela só com "Drivers e codecs", "Desenvolvimento" e a instalação

### Requirement: Onde não vale

Em sistemas sem `apt-get` e na sessão ao vivo do pendrive, as etapas SHALL aparecer com um aviso (só para sistemas Debian e Ubuntu; só depois de instalar o Glove OS) e sem opções.

#### Scenario: Sessão ao vivo
- **WHEN** o assistente roda no pendrive do Glove OS
- **THEN** a etapa "Drivers e codecs" mostra "Disponível depois de instalar o Glove OS" e Continuar segue em frente

### Requirement: Metas de pronto

A leitura do sistema e do hardware, o catálogo de pacotes e a mudança dos repositórios SHALL ter testes de unidade com amostras de Debian (deb822 e clássico), Ubuntu, Mint e Fedora e das placas NVIDIA, AMD, Intel, Realtek e Broadcom. O roteiro gerado SHALL passar no `bash -n` em todas as combinações testadas. Com `GLOVE_TEST=1`, nada SHALL ser instalado: a instalação é simulada até o fim.

#### Scenario: Testes
- **WHEN** os testes de `glove-extras` rodam
- **THEN** todos passam, e cada roteiro testado é aceito pelo `bash -n`
