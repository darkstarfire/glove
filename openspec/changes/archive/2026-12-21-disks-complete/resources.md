# Fontes

- GParted, código de referência (clonado de https://gitlab.gnome.org/GNOME/gparted, commit 6087ab8):
  - `src/fat16.cc`: FAT16 de 16 MiB a 4095 MiB, FAT32 de 33 MiB a 2 TiB; `mkfs.fat -F16|-F32 -v -I -n RÓTULO`.
  - `src/btrfs.cc` (mínimo 256 MiB), `src/xfs.cc` (300 MiB), `src/nilfs2.cc` (128 MiB + 4 KiB), `src/ntfs.cc`
    (2 MiB).
  - `src/Utils.cc`, `get_filesystem_label_maxlength`: tamanho máximo do rótulo de cada formato.
  - `src/DialogManageFlags.cc`, `src/Dialog_Partition_New.cc`, `src/OperationCopy.cc`: marcas, nova partição e
    copiar/colar.
- udisks 2.10.1 (Debian 13), pela introspecção D-Bus em `/org/freedesktop/UDisks2`:
  - `Manager.SupportedFilesystems`, `Manager.CanFormat/CanResize/CanCheck` (o programa que falta).
  - `Block.Format(type, {label, erase, take-ownership, mkfs-args, …})` (`mkfs-args` está no udisksd).
  - `Partition.SetFlags/SetType/SetName/SetUUID/Resize/Delete`, `Filesystem.SetUUID/SetLabel/Resize/Check/Repair`.
  - `PartitionTable.CreatePartition(offset, size, type, name, {partition-type: primary|extended|logical})`.
  - `Block.OpenForBackup/OpenForRestore` (a cópia bloco a bloco), `Manager.LoopSetup` (o teste de integração).
- libblockdev 3.3 (`libbd_fs.so.3`): as regras do UUID (RFC 4122 em ext/XFS/Btrfs/swap; FAT e exFAT até 32 bits em
  hexadecimal; NTFS 8 ou 16 hexadecimais; UDF 16 hexadecimais minúsculos); o redimensionar FAT pelo `vfat-resize`
  do pacote `libblockdev-tools`.
- Especificação UEFI 2.10, §5.3.3 (atributos da entrada GPT: bit 0 necessária à plataforma, bit 2 inicializável
  pela BIOS antiga; bits 60, 62 e 63 do tipo dados básicos da Microsoft: só leitura, oculta, sem letra/montagem).
- Pacotes do Debian 13: xfsprogs 6.13, f2fs-tools 1.16, nilfs-tools 2.2.11, udftools 2.3, libblockdev-tools 3.3
  (`apt-cache policy`).
