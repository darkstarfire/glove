## Why

O usuário quer que o Discos sirva para todo trabalho com discos rígidos, SSDs, pendrives e cartões, como o
GParted: hoje ele grava pendrives inicializáveis (até do Windows), mas só formata em 5 sistemas de arquivos, não
cria FAT16, não mexe nas marcas da partição, não troca o UUID nem copia partições. E as folhas do Discos
(Formatar, Nova partição, Editar, Redimensionar, Saúde) ainda são desenhadas dentro da janela, fora da regra do
Glove de que confirmar algo é sempre uma janela própria (como os alertas e o Abrir/Salvar).

## What Changes

- Toda folha do Discos vira uma janela própria, presa à janela do Discos: o Glove a põe no centro e por cima; a
  janela do Discos fica parada enquanto ela está aberta; o botão vermelho e o Esc cancelam. O kit ganha
  `Ui::open_dialog_window` para isso (glove-ui).
- Formatos, com os limites e as opções do GParted: Ext4, Ext3, Ext2, FAT32, FAT16, exFAT, NTFS, Btrfs, XFS, F2FS,
  NILFS2, UDF, Troca (swap) do Linux e Sem formato. O que falta instalar aparece com o nome do pacote e não deixa
  confirmar; tamanhos fora do limite do formato (FAT16 de 16 MiB a 4095 MiB, FAT32 de 33 MiB a 2 TiB, Btrfs a
  partir de 256 MiB, XFS de 300 MiB, NILFS2 de 128 MiB) avisam e não deixam confirmar; o nome do volume respeita o
  tamanho máximo de cada formato.
- Formatar um volume ganha "Apagar com zeros", como já tem o disco inteiro.
- Criar partição: escolher o espaço livre antes dela (alinhado em MiB), e em disco MBR, Primária, Estendida ou
  Lógica.
- Editar partição: mais tipos (Linux raiz, pessoal, LVM, RAID, BIOS, reservada e recuperação do Windows, Mac,
  FreeBSD…), as marcas (GPT: necessária ao sistema, inicializável na BIOS antiga, só leitura, oculta, não montar
  sozinha; MBR: ativa/inicializável) e "Gerar um UUID novo" para o sistema de arquivos.
- Copiar e Colar partição (como o GParted): Copiar no volume, Colar num espaço livre de qualquer disco, cópia bloco
  a bloco com o andamento e o Cancelar; a cópia maior que a original ocupa o espaço todo e ganha um UUID novo.
- Informações do volume: tipo, marcas, setores de início e fim, nome da partição.
- A ISO e o pacote passam a trazer xfsprogs, f2fs-tools, nilfs-tools, udftools e libblockdev-tools (redimensionar
  FAT).
- Ajuda do Discos (pt e en).

## Capabilities

### New Capabilities

- `disks`: o Discos como ferramenta completa de partições e formatos.

### Modified Capabilities

(nenhuma)

## Impact

- `ui/crates/ui` (glove-ui): `open_dialog_window` nas duas plataformas (Wayland e GTK).
- `crates/disks`: `dialogos.rs` (janelas), `formatos.rs` (tabela dos formatos), `udisks.rs` (mkfs-args, marcas,
  UUID, cópia), `main.rs`.
- `data/iso/package-lists/glove.list.chroot`, `glove-setup-tool.sh` (recomendados do pacote).
- `crates/help`, `locales/en.po`.

## Fora do escopo

- Mover o começo de uma partição (o udisks não move dados; o GParted faz isso com cópia própria).
- Criar e abrir volumes criptografados (LUKS), LVM e RAID.
- Tabelas que não sejam GPT e MBR (Mac, BSD, Sun, Amiga…).
- HFS, HFS+, JFS, ReiserFS, bcachefs e Minix: o udisks do Debian 13 não os formata.
- O Glove OS BSD (geom): continua compilando e com os formatos de hoje.

## Pronto quando

- Teste de integração num disco de imagem (loop, sem senha): cria GPT e MBR, uma partição de cada formato
  instalado e confere pelo udisks o tipo, o rótulo, o tamanho FAT16/FAT32 (blkid `VERSION`), as marcas, o UUID
  novo e uma cópia colada (conteúdo igual byte a byte e UUID diferente). Todos passam.
- Testes de unidade da tabela de formatos (limites, nomes, mkfs-args, tipos de partição, UUIDs válidos pelas regras
  do libblockdev).
- Na sessão oculta: cada janela de diálogo abre como janela própria (o compositor lista uma janela a mais, com
  dona), a de baixo não responde, e Esc/Cancelar/botão vermelho fecham sem fazer nada.
- cpu-audit do Discos sem pixels pintados na CPU por quadro (como hoje).
