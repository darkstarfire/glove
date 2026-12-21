//! Teste de integração do Discos num disco de imagem (loop) ligado pelo próprio usuário:
//! o udisks deixa mexer nele sem senha. Quem julga é o udisks (o que ele lê do disco
//! pelo blkid): o tipo, o nome, a versão do FAT, as marcas e o UUID.
//!
//!     GLOVE_DISKS_NO_AUTH=1 cargo test -p glove-disks -- --ignored --test-threads=1
//!
//! Abrir o disco para ler e gravar bloco a bloco (Copiar/Colar) e passar opções ao mkfs
//! (`mkfs-args`: FAT32 pequeno, FAT16 grande) pedem a senha de administrador mesmo no
//! disco de imagem: esses rodam à parte, com alguém para digitar a senha.
//!
//!     GLOVE_DISKS_ADMIN_TEST=1 cargo test -p glove-disks -- --ignored --test-threads=1
//!
//! Ignorado por padrão: precisa do udisks2 rodando (não roda no CI).

use crate::formatos::{self, ALL};
use crate::udisks::{self, Block, Model};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const MIB: u64 = 1024 * 1024;

/// O disco de imagem: o arquivo e o bloco no udisks; desligado e apagado no fim.
struct LoopDisk {
    file: PathBuf,
    block: String,
}

impl LoopDisk {
    fn new(name: &str, size: u64) -> LoopDisk {
        let dir = std::env::var_os("TMPDIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        let file = dir.join(format!("glove-disks-{name}-{}.img", std::process::id()));
        let f = std::fs::File::create(&file).unwrap();
        f.set_len(size).unwrap();
        drop(f);
        let block = udisks::loop_setup_mode(&file, false).expect("LoopSetup (o udisks2 está rodando?)");
        LoopDisk { file, block }
    }
}

impl Drop for LoopDisk {
    fn drop(&mut self) {
        // Desmonta o que ficou montado e desliga a imagem.
        if let Ok(m) = model() {
            for b in m.blocks.iter().filter(|b| b.mounted().is_some() && b.part.as_ref().is_some_and(|p| p.table == self.block)) {
                let _ = udisks::unmount(&b.path);
            }
        }
        let _ = udisks::loop_delete(&self.block);
        let _ = std::fs::remove_file(&self.file);
    }
}

/// Este grupo roda agora? Os sem senha com `GLOVE_DISKS_NO_AUTH` (sem ele, algo que
/// pedisse senha abriria a janela de senha na tela); os com senha com
/// `GLOVE_DISKS_ADMIN_TEST`.
fn group(admin: bool) -> bool {
    let on = std::env::var_os(if admin { "GLOVE_DISKS_ADMIN_TEST" } else { "GLOVE_DISKS_NO_AUTH" }).is_some();
    if !on {
        eprintln!("pulado: rode com {}=1", if admin { "GLOVE_DISKS_ADMIN_TEST" } else { "GLOVE_DISKS_NO_AUTH" });
    }
    on
}

fn model() -> Result<Model, String> {
    let c = zbus::blocking::Connection::system().map_err(|e| e.to_string())?;
    Model::read(&c).map_err(|e| e.to_string())
}

/// Espera o bloco aparecer no udisks com o que `ok` pede (ele lê o disco aos poucos).
fn wait_block(path: &str, ok: impl Fn(&Block) -> bool) -> Block {
    let t = Instant::now();
    loop {
        if let Some(b) = model().ok().and_then(|m| m.blocks.into_iter().find(|b| b.path == path)) {
            if ok(&b) {
                return b;
            }
            if t.elapsed() > Duration::from_secs(15) {
                panic!("{path}: o udisks não mostrou o esperado a tempo: {b:?}");
            }
        } else if t.elapsed() > Duration::from_secs(15) {
            panic!("{path} não apareceu");
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Cria partições de `size` em sequência a partir de 1 MiB.
struct Cursor(u64);

impl Cursor {
    fn take(&mut self, size: u64) -> u64 {
        let at = self.0;
        self.0 += size;
        at
    }
}

/// Os formatos que este computador cria (os outros aparecem como "falta instalar").
fn installed() -> Vec<&'static formatos::Fmt> {
    ALL.iter().filter(|f| f.kind == "empty" || udisks::can_format(f.kind).is_ok()).collect()
}

#[test]
#[ignore]
fn cada_formato_numa_tabela_gpt() {
    if !group(false) {
        return;
    }
    let d = LoopDisk::new("gpt", 3072 * MIB);
    udisks::format_with(&d.block, "gpt", "", false).unwrap();
    wait_block(&d.block, |b| b.table.as_deref() == Some("gpt"));
    let mut at = Cursor(MIB);
    let mut done = Vec::new();
    for f in installed() {
        // O FAT32 a partir de 512 MiB, onde o mkfs.fat o faz sem `-F` (sem senha).
        let size = if f.key == "fat32" { formatos::FAT_AUTO_32 + 8 * MIB } else { f.min.max(48 * MIB).div_ceil(MIB) * MIB };
        let args = formatos::mkfs_args(f.key, size);
        assert!(args.is_empty(), "{}: sem senha, sem mkfs-args", f.key);
        let label = formatos::clean_label(f.key, &format!("t {}", f.key));
        let kind = if f.kind == "empty" { "" } else { f.kind };
        let p = udisks::create_partition_with(&d.block, at.take(size), size, f.ptype.0, "", kind, &label, args).unwrap_or_else(|e| panic!("{}: {e}", f.key));
        let b = wait_block(&p, |b| f.kind == "empty" || b.fstype == f.kind);
        let part = b.part.clone().unwrap();
        assert_eq!(part.ptype.to_ascii_lowercase(), f.ptype.0, "{}: tipo da partição", f.key);
        if f.kind != "empty" {
            assert_eq!(b.label, label, "{}: nome", f.key);
        } else {
            assert_eq!(b.fstype, "", "sem formato");
        }
        match f.key {
            "fat16" => assert_eq!(b.version, "FAT16"),
            "fat32" => assert_eq!(b.version, "FAT32"),
            _ => {}
        }
        done.push(f.key);
    }
    eprintln!("formatos criados: {done:?}");
    for k in ["ext4", "fat32", "fat16", "exfat", "ntfs", "btrfs", "swap", "empty"] {
        assert!(done.contains(&k), "{k} não foi testado (falta o programa?)");
    }
}

#[test]
#[ignore]
fn mbr_primaria_estendida_logica_e_ativa() {
    if !group(false) {
        return;
    }
    let d = LoopDisk::new("mbr", 512 * MIB);
    udisks::format_with(&d.block, "dos", "", false).unwrap();
    wait_block(&d.block, |b| b.table.as_deref() == Some("dos"));
    let fat16 = formatos::get("fat16").unwrap();
    let p1 = udisks::create_partition_with(&d.block, MIB, 64 * MIB, fat16.ptype.1, "primary", "vfat", "PRIMARIA", formatos::mkfs_args("fat16", 64 * MIB)).unwrap();
    let b1 = wait_block(&p1, |b| b.fstype == "vfat");
    assert_eq!(b1.version, "FAT16");
    assert_eq!(b1.part.as_ref().unwrap().ptype, "0x0e");
    let ext = udisks::create_partition_with(&d.block, 65 * MIB, 400 * MIB, "0x05", "extended", "", "", &[]).unwrap();
    let be = wait_block(&ext, |b| b.part.as_ref().is_some_and(|p| p.container));
    assert!(be.part.unwrap().container);
    let l = udisks::create_partition_with(&d.block, 66 * MIB, 100 * MIB, "0x83", "logical", "ext4", "logica", &[]).unwrap();
    let bl = wait_block(&l, |b| b.fstype == "ext4");
    assert!(bl.part.as_ref().unwrap().contained, "a partição dentro da estendida é lógica");
    // A marca de ativa (0x80) na primária.
    udisks::set_flags(&p1, 0x80).unwrap();
    let b1 = wait_block(&p1, |b| b.part.as_ref().is_some_and(|p| p.flags == 0x80));
    assert_eq!(b1.part.unwrap().flags, 0x80);
}

#[test]
#[ignore]
fn marcas_gpt_e_uuid_novo() {
    if !group(false) {
        return;
    }
    let d = LoopDisk::new("flags", 256 * MIB);
    udisks::format_with(&d.block, "gpt", "", false).unwrap();
    wait_block(&d.block, |b| b.table.as_deref() == Some("gpt"));
    let p = udisks::create_partition_with(&d.block, MIB, 64 * MIB, formatos::MS_DATA.0, "", "ext4", "marcas", &[]).unwrap();
    let old = wait_block(&p, |b| b.fstype == "ext4");
    let flags = 1u64 << 2 | 1u64 << 62;
    udisks::set_flags(&p, flags).unwrap();
    wait_block(&p, |b| b.part.as_ref().is_some_and(|x| x.flags == flags));
    let u = formatos::new_uuid("ext4").unwrap();
    udisks::set_fs_uuid(&p, &u).unwrap();
    let b = wait_block(&p, |b| b.uuid == u);
    assert_ne!(b.uuid, old.uuid);
    // FAT: 32 bits em hexadecimal, que o blkid mostra como XXXX-XXXX.
    let q = udisks::create_partition_with(&d.block, 65 * MIB, 64 * MIB, formatos::MS_DATA.0, "", "vfat", "UUIDFAT", &[]).unwrap();
    wait_block(&q, |b| b.fstype == "vfat");
    let v = formatos::new_uuid("vfat").unwrap();
    udisks::set_fs_uuid(&q, &v).unwrap();
    wait_block(&q, |b| b.uuid.replace('-', "").eq_ignore_ascii_case(&v));
}

#[test]
#[ignore]
fn copiar_e_colar_partição_maior() {
    if !group(true) {
        return;
    }
    let d = LoopDisk::new("copy", 512 * MIB);
    udisks::format_with(&d.block, "gpt", "", false).unwrap();
    wait_block(&d.block, |b| b.table.as_deref() == Some("gpt"));
    let src = udisks::create_partition_with(&d.block, MIB, 100 * MIB, formatos::LINUX_DATA.0, "", "ext4", "origem", &[]).unwrap();
    let s = wait_block(&src, |b| b.fstype == "ext4");
    // Um arquivo na origem, para conferir na cópia. Montado em silêncio: a sessão do
    // Glove não põe o volume na mesa nem abre a janela dele.
    glove_config::discos::mark_quiet(&s.device);
    let at = udisks::mount(&src).unwrap();
    let marker = format!("glove {}", std::process::id());
    std::fs::write(PathBuf::from(&at).join("marca.txt"), &marker).unwrap_or_else(|e| panic!("{at}: {e}"));
    let src_total = crate::statvfs(std::path::Path::new(&at)).unwrap().0;
    let s = wait_block(&src, |b| b.mounted().is_some());
    let p = std::sync::Arc::new(crate::gravar::Progress::default());
    let c = crate::gravar::Copy { src: src.clone(), src_size: s.size, src_mounted: true, fstype: "ext4".into(), table: d.block.clone(), offset: 101 * MIB, size: 200 * MIB, ptype: formatos::LINUX_DATA.0.into(), kind: String::new() };
    let dst = crate::gravar::copy_partition(c, p.clone()).unwrap();
    assert!(*p.fraction.lock().unwrap() >= 0.99);
    let b = wait_block(&dst, |b| b.fstype == "ext4" && !b.uuid.is_empty() && b.uuid != s.uuid);
    assert_eq!(b.label, "origem");
    assert_eq!(b.size, 200 * MIB);
    glove_config::discos::mark_quiet(&b.device);
    let at = udisks::mount(&dst).unwrap();
    assert_eq!(std::fs::read_to_string(PathBuf::from(&at).join("marca.txt")).unwrap(), marker);
    let total = crate::statvfs(std::path::Path::new(&at)).unwrap().0;
    assert!(total > src_total * 3 / 2, "o volume colado ocupa o espaço todo ({total} contra {src_total})");
    udisks::unmount(&dst).unwrap();
}

#[test]
#[ignore]
fn fat_escolhido_contra_o_padrao_do_mkfs() {
    if !group(true) {
        return;
    }
    let d = LoopDisk::new("fatargs", 1024 * MIB);
    udisks::format_with(&d.block, "gpt", "", false).unwrap();
    wait_block(&d.block, |b| b.table.as_deref() == Some("gpt"));
    // FAT32 pequeno e FAT16 grande: os dois só com `-F`.
    for (key, at, size, want) in [("fat32", MIB, 100 * MIB, "FAT32"), ("fat16", 101 * MIB, 600 * MIB, "FAT16")] {
        let args = formatos::mkfs_args(key, size);
        assert!(!args.is_empty());
        let p = udisks::create_partition_with(&d.block, at, size, formatos::MS_DATA.0, "", "vfat", "ARGS", args).unwrap();
        let b = wait_block(&p, |b| b.fstype == "vfat");
        assert_eq!(b.version, want, "{key}");
    }
}

#[test]
#[ignore]
fn formatar_disco_com_formato() {
    if !group(false) {
        return;
    }
    let size = 1024 * MIB;
    let d = LoopDisk::new("disco", size);
    let parts = |d: &LoopDisk| -> Vec<Block> { model().unwrap().blocks.into_iter().filter(|b| b.part.as_ref().is_some_and(|p| p.table == d.block)).collect() };
    // GPT + FAT32: uma partição do disco todo, a partir de 1 MiB.
    crate::format_disk(&d.block, size, "gpt", false, "fat32", "meu pendrive").unwrap();
    let t = Instant::now();
    while parts(&d).first().is_none_or(|b| b.fstype != "vfat") {
        assert!(t.elapsed() < Duration::from_secs(15), "a partição não apareceu");
        std::thread::sleep(Duration::from_millis(200));
    }
    let p = parts(&d);
    assert_eq!(p.len(), 1);
    let (b, part) = (&p[0], p[0].part.clone().unwrap());
    assert_eq!((b.version.as_str(), b.label.as_str()), ("FAT32", "MEU PENDRIVE".get(..11).unwrap()));
    assert_eq!(part.offset, MIB);
    assert!(b.size > size - 3 * MIB, "ocupa o disco todo: {}", b.size);
    assert_eq!(part.ptype, formatos::get("fat32").unwrap().ptype.0);
    // MBR + NTFS: primária 0x07.
    crate::format_disk(&d.block, size, "dos", false, "ntfs", "Dados").unwrap();
    let t = Instant::now();
    while parts(&d).first().is_none_or(|b| b.fstype != "ntfs") {
        assert!(t.elapsed() < Duration::from_secs(15), "a partição NTFS não apareceu");
        std::thread::sleep(Duration::from_millis(200));
    }
    let p = parts(&d);
    assert_eq!((p.len(), p[0].part.as_ref().unwrap().ptype.as_str(), p[0].label.as_str()), (1, "0x07", "Dados"));
    // Sem tabela + exFAT: o próprio disco é o volume.
    crate::format_disk(&d.block, size, "empty", false, "exfat", "CARTAO").unwrap();
    let b = wait_block(&d.block, |b| b.fstype == "exfat");
    assert_eq!(b.table, None);
    assert_eq!(b.label, "CARTAO");
    // Só a tabela, sem formato.
    crate::format_disk(&d.block, size, "gpt", false, "", "").unwrap();
    wait_block(&d.block, |b| b.table.as_deref() == Some("gpt"));
    std::thread::sleep(Duration::from_millis(500));
    assert!(parts(&d).is_empty());
}
