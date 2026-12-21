## Contexto

O Discos fala com o udisks2 (D-Bus) e cada operação que muda um disco pede a senha pelo polkit (a janela do
`glove-auth`). As folhas eram desenhadas por cima da janela (`dialogos::sheet`). Fontes: ver `resources.md`.

## Decisões

### Diálogos em janela própria
`Ui::open_dialog_window(id, opts)` (glove-ui) abre uma janela do mesmo app presa à que pediu (xdg `set_parent`
no Wayland, `transient_for` no GTK): o compositor já põe janelas com dona no centro, por cima. O Discos abre o
diálogo na janela 10 (`DIALOG_WIN`) com o tamanho de cada formulário; `App::ui` desenha `dialogos::window` quando
`ui.window_id() == DIALOG_WIN`. A janela do Discos fica com `set_enabled(false)` enquanto `self.dialog` existe.
Fechar pelo botão vermelho (`close_window`) e Esc = Cancelar. Os alertas (Apagar, Restaurar, Gravar) já são
janelas próprias pelo `ui.alert`.

### Tabela de formatos (`formatos.rs`)
Uma linha por formato: chave, tipo no udisks, `mkfs-args`, nome, mínimo, máximo, rótulo máximo, tipo de partição
GPT e MBR. FAT16 e FAT32 são o mesmo tipo `vfat` com `-F 16`/`-F 32`. A disponibilidade vem de
`Manager.CanFormat` (lida uma vez numa thread, ao abrir); o pacote do Debian que falta vem de um mapa programa →
pacote. Limites e rótulos seguem o GParted (`resources.md`).

### Partições
- Espaço antes: `offset = início do livre + antes`, alinhado a 1 MiB; o tamanho máximo diminui junto.
- MBR: `partition-type` = `primary`/`extended`/`logical` no `CreatePartition`; Estendida não é formatada; dentro
  da estendida, só Lógica.
- Marcas: `Partition.SetFlags` com a máscara (GPT bits 0, 2, 60, 62, 63; MBR 0x80); as outras ficam como estão.
- UUID novo: gerado no Discos pelas regras do libblockdev e passado ao `Filesystem.SetUUID` (F2FS não muda).

### Copiar e Colar
Copiar guarda o bloco de origem. Colar num livre de tamanho suficiente abre o diálogo (tamanho, entre o da origem
e o livre). Faz: desmonta a origem, cria a partição (tipo da origem, sem formatar), abre a origem com
`OpenForBackup` e o destino com `OpenForRestore` e copia em pedaços de 4 MiB com o andamento
(`gravar::Progress`), confere os primeiros e últimos 4 MiB, `wait_fs`, cresce o sistema de arquivos se o
destino for maior e dá um UUID novo (dois volumes com o mesmo UUID confundem o sistema).

## Quem julga

- O udisks e o `blkid` (independentes do código novo) dizem o que ficou no disco: tipo, rótulo, `VERSION` do FAT,
  marcas, UUID. O teste de integração (`cargo test -p glove-disks -- --ignored`) usa um disco de imagem montado
  pelo `LoopSetup` do próprio usuário (sem senha) e confere tudo por eles.
- Na sessão oculta, o compositor (`glove-ctl` e as capturas) confirma a janela nova com dona.
- `tools/cpu-audit/audit.sh OUT glove-disks`: nenhum pixel pintado na CPU.

## Riscos

- Copiar um volume montado daria uma cópia inconsistente: a origem é desmontada antes, e um volume do sistema não
  pode ser copiado.
- `mkfs-args` exige udisks 2.10 (o Debian 13 tem 2.10.1); sem ele, FAT16 sai como FAT32 (o udisks recusa a opção
  desconhecida e o erro aparece).
