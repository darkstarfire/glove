## 1. Medição

- [x] 1.1 Teste de integração num disco de imagem (`LoopSetup` gravável, sem senha): tabela GPT/MBR, formatos,
  FAT16/FAT32 pelo blkid, marcas, UUID, copiar/colar; ignorado por padrão.
- [x] 1.2 Testes de unidade da tabela de formatos (limites, rótulos, tipos, mkfs-args, UUIDs).

## 2. Kit

- [x] 2.1 `Ui::open_dialog_window` (Wayland `set_parent`, GTK `transient_for`); glove-ui 0.2.173.

## 3. Discos

- [x] 3.1 Diálogos em janela própria (`DIALOG_WIN`), janela de baixo parada, Esc/botão vermelho cancelam.
- [x] 3.2 `formatos.rs`: os 14 formatos, disponibilidade (`CanFormat`) e pacote que falta, limites e rótulos.
- [x] 3.3 Formatar volume com zeros; formatar com `mkfs-args`.
- [x] 3.4 Criar partição: espaço antes, Primária/Estendida/Lógica.
- [x] 3.5 Editar: tipos, marcas, nome, UUID novo.
- [x] 3.6 Copiar e Colar partição com andamento.
- [x] 3.7 Informações do volume: tipo, marcas, setores.

## 4. Sistema e Ajuda

- [x] 4.1 ISO e recomendados: xfsprogs, f2fs-tools, nilfs-tools, udftools, libblockdev-tools.
- [x] 4.2 Ajuda do Discos e traduções (en.po).

## 5. Verificação e versão

- [x] 5.1 Teste de integração, testes de unidade, sessão oculta, cpu-audit.
- [x] 5.2 Versão glove-ui e Glove OS, CI (v0.15.169: ISO Debian e BSD, pacotes e repositórios verdes).

## Medições (21/12/2026)

- Teste de integração sem senha (`GLOVE_DISKS_NO_AUTH=1`, disco de imagem): 5 de 5. Formatos conferidos pelo udisks
  e blkid: ext4, fat32, exfat, ntfs, btrfs, ext3, ext2, fat16, swap e sem formato (XFS, F2FS, NILFS2 e UDF sem o
  programa nesta máquina: aparecem como "falta instalar"). MBR primária FAT16 (0x0e), estendida, lógica, ativa
  0x80; GPT bits 2 e 62; UUID novo no ext4 e no FAT.
- O udisks pede a senha de administrador para `mkfs-args` e para abrir o disco bloco a bloco
  (`OpenForBackup/OpenForRestore`) mesmo no disco de imagem do usuário: o FAT32 pequeno, o FAT16 grande e o
  Copiar/Colar ficam no grupo `GLOVE_DISKS_ADMIN_TEST=1`, que precisa de alguém para digitar a senha. Para não pedir
  senha onde hoje não pede, o `-F` só vai quando o mkfs.fat escolheria o outro FAT (ele faz FAT16 abaixo de 512 MiB
  e FAT32 dali para cima, conferido com o blkid).
- Sessão oculta (Xvfb + winit): os diálogos abrem como janela própria no centro; um clique na janela do Discos não
  muda nada nela e o diálogo continua por cima; Esc (nas duas janelas), Cancelar e o botão vermelho fecham sem
  mudar nada. De ponta a ponta no disco de imagem: FAT32 de 0,6 GB com 10 MiB antes (começo em 11 MiB, nome
  "PENDRIVE TE"), Oculta + UUID novo, Formatar para Ext4 (tipo virou Linux, a marca ficou), Colar sem senha falha e
  apaga a partição começada.
- cpu-audit do Discos: 0 pixels da CPU por quadro.
