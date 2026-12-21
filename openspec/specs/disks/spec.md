# disks Specification

## Purpose
O Discos como ferramenta completa de discos, partições e formatos (como o GParted), com cada diálogo numa janela própria. Arquivado de `disks-complete` (0.15.169).

## Requirements

### Requirement: Dialogs are windows of their own
Every form of Discos (Nova partição, Formatar, Formatar Disco, Editar, Redimensionar, Colar, Saúde) SHALL open as a
window of its own, attached to the Discos window (centered and on top), never drawn inside the Discos window.
While it is open, the Discos window SHALL not respond to clicks, keys or menus. Cancelar, Esc and the window's
close button SHALL close it without changing anything.

#### Scenario: Formatting a disk
- **WHEN** the user clicks Formatar Disco…
- **THEN** a new window "Formatar o disco “NOME”" appears centered over Discos, with the partition table choice,
  and the map behind it does not react to clicks

#### Scenario: Cancelling with the close button
- **WHEN** the user closes the dialog window with its red button
- **THEN** the window closes, nothing is changed on the disk and Discos responds again

### Requirement: Every common filesystem can be created
Formatar and Criar Partição SHALL offer Ext4, Ext3, Ext2, FAT32, FAT16, exFAT, NTFS, Btrfs, XFS, F2FS, NILFS2, UDF,
Troca (swap) and Sem formato. A format whose program is missing SHALL show the Debian package to install and SHALL
NOT be confirmable. A size outside the format's limits (FAT16 16 MiB–4095 MiB, FAT32 33 MiB–2 TiB, Btrfs ≥ 256 MiB,
XFS ≥ 300 MiB, NILFS2 ≥ 128 MiB) SHALL be explained and SHALL NOT be confirmable. The volume name SHALL be cut to the
format's maximum (FAT 11 characters in capitals, Ext 16, XFS 12, swap 15, NTFS 128…). The partition type SHALL
follow the format (FAT16 0x0e, FAT32 0x0c, swap 0x82 or the Linux swap GUID, NTFS/exFAT 0x07 or Microsoft basic
data, Linux formats 0x83 or Linux data).

#### Scenario: A FAT16 pen drive
- **WHEN** the user formats a 2 GB partition as FAT16 named "pendrive"
- **THEN** the volume is FAT16 (blkid VERSION FAT16) labelled "PENDRIVE"

#### Scenario: FAT16 too big
- **WHEN** the user picks FAT16 for a 16 GB partition
- **THEN** the dialog says FAT16 goes up to 4095 MiB and Formatar is off

#### Scenario: Tool missing
- **WHEN** xfsprogs is not installed and the user picks XFS
- **THEN** the dialog says to install xfsprogs and Formatar is off

#### Scenario: Erase with zeros
- **WHEN** the user checks Apagar com zeros when formatting a volume
- **THEN** the whole volume is written with zeros before the new filesystem

### Requirement: Partitions are created where and as the user chooses
Criar Partição SHALL accept the free space before the partition (MB, aligned to 1 MiB) besides the size, and on an
MBR disk SHALL offer Primária, Estendida and Lógica (only Lógica inside an extended partition, Estendida only when
there is none). An extended partition SHALL NOT be formatted.

#### Scenario: Space before
- **WHEN** the user creates a 1 GB partition with 100 MB free before it
- **THEN** the partition starts 100 MiB after the beginning of the free space

#### Scenario: Logical partitions
- **WHEN** the user creates an Estendida on an MBR disk and then a partition in its free space
- **THEN** the second one is a logical partition inside the extended one

### Requirement: Partition type, flags and UUID can be changed
Editar SHALL offer the partition types Linux, Linux raiz, Linux pessoal, Linux troca, Linux LVM, Linux RAID, Sistema
EFI, Inicialização da BIOS, Dados do Windows, FAT32, FAT16, Reservada e Recuperação do Windows, Mac HFS+ and APFS
and the FreeBSD types; the flags (GPT: Necessária ao sistema, Inicializável na BIOS antiga, Só leitura, Oculta, Não
montar sozinha; MBR: Ativa); the name; and Gerar um UUID novo for the filesystem (not offered for F2FS). Flags not
shown SHALL be kept.

#### Scenario: Marking the MBR partition active
- **WHEN** the user checks Ativa on an MBR partition and confirms
- **THEN** the partition has the boot flag (0x80) and the others keep theirs

#### Scenario: New UUID
- **WHEN** the user checks Gerar um UUID novo on an unmounted ext4 volume
- **THEN** the volume's UUID is a new valid RFC 4122 UUID

### Requirement: Partitions can be copied and pasted
Copiar on an unmounted, non-system volume and Colar on a free space at least as big (on any disk) SHALL create a
partition with the same type and an exact copy of the contents, with progress and Cancelar. A copy bigger than the
source SHALL grow the filesystem to fill it when the filesystem can grow. The copy SHALL get a new filesystem UUID.

#### Scenario: Copying a pen drive partition to another disk
- **WHEN** the user copies a 1 GB ext4 partition and pastes it in 2 GB of free space on another disk
- **THEN** the new partition has the same files, fills 2 GB and has a different UUID

### Requirement: Done targets
The change SHALL be done when the ignored integration test on a loop disk image passes for every installed format,
flags, UUID and copy; the unit tests of the format table pass; the hidden-session check shows each dialog as a
window with a parent; and the CPU audit of Discos paints no pixels on the CPU.

#### Scenario: Integration test
- **WHEN** `cargo test -p glove-disks -- --ignored` runs on a machine with udisks2
- **THEN** every case passes, checked through udisks and blkid
