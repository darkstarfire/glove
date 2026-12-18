//! Screen recording: which FFmpeg encoder records, and with which arguments.
//!
//! The video card comes first: `gpu` finds the cards (vendor and driver), tests with a
//! real encoding what each one records (H.264, HEVC, AV1) and keeps the result. `choose`
//! takes the first hardware encoder that records the chosen format (NVENC, then VA-API,
//! then Quick Sync) and falls back to the processor (x264). One quality scale (High,
//! Medium, Small) becomes the right setting of each encoder.

use glove_config::tr;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

pub mod camera;
pub mod gpu;
mod sessao;
mod settings;
pub use camera::{cameras, Camera};
pub use gpu::{hardware, hardware_cached, Gpu, Hardware, HwEncoder};
pub use sessao::{
    espaco_livre, iniciar, iniciar_software, juntar, montar_args, pasta_padrao, registrar_saida, ActiveRecording,
    Encerramento, RecordingRequest, MIN_LIVRE_GRAVANDO,
};
pub use settings::{RecordingSettings, CAMERA_MAX, CAMERA_MIN};

/// How the video is encoded. Sets the input arguments and the filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoBackend {
    Nvenc,
    Vaapi,
    Qsv,
    Software,
}

impl VideoBackend {
    /// The backend of an FFmpeg encoder, by its name.
    pub fn of(codec: &str) -> VideoBackend {
        if codec.ends_with("_nvenc") {
            VideoBackend::Nvenc
        } else if codec.ends_with("_vaapi") {
            VideoBackend::Vaapi
        } else if codec.ends_with("_qsv") {
            VideoBackend::Qsv
        } else {
            VideoBackend::Software
        }
    }

    /// The name the user sees.
    pub fn name(self) -> &'static str {
        match self {
            VideoBackend::Nvenc => "NVENC",
            VideoBackend::Vaapi => "VA-API",
            VideoBackend::Qsv => "Quick Sync",
            VideoBackend::Software => "x264",
        }
    }

    /// Order of preference among the hardware encoders.
    fn rank(self) -> u8 {
        match self {
            VideoBackend::Nvenc => 0,
            VideoBackend::Vaapi => 1,
            VideoBackend::Qsv => 2,
            VideoBackend::Software => 3,
        }
    }
}

/// The video format of the recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    H264,
    Hevc,
    Av1,
}

impl Format {
    pub const ALL: [Format; 3] = [Format::H264, Format::Hevc, Format::Av1];

    /// The format of an FFmpeg encoder, by its name.
    pub fn of(codec: &str) -> Option<Format> {
        if codec.starts_with("h264") || codec == "libx264" {
            Some(Format::H264)
        } else if codec.starts_with("hevc") || codec == "libx265" {
            Some(Format::Hevc)
        } else if codec.starts_with("av1") {
            Some(Format::Av1)
        } else {
            None
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Format::H264 => "H.264",
            Format::Hevc => "HEVC",
            Format::Av1 => "AV1",
        }
    }
}

/// The quality the user chose: the same scale for every encoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    #[default]
    High,
    Medium,
    Small,
}

impl Quality {
    pub const ALL: [Quality; 3] = [Quality::High, Quality::Medium, Quality::Small];

    fn pick<T: Copy>(self, v: [T; 3]) -> T {
        v[self as usize]
    }
}

/// Who encodes: the card when it can (Automático), the card only, or the processor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum EncoderChoice {
    #[default]
    Auto,
    Gpu,
    Cpu,
}

/// The encoding chosen for a recording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncoderConfig {
    pub backend: VideoBackend,
    pub video_codec: &'static str,
    /// The audio encoder (`-c:a`). `None` when there is none: recorded without sound.
    pub audio_codec: Option<&'static str>,
    /// The output `-pix_fmt`. `None` when the filter (`hwupload`) or the encoder takes
    /// the frames as they come.
    pub pixel_format: Option<&'static str>,
    /// Arguments before `-f rawvideo -i pipe:0` (e.g. `-vaapi_device`).
    pub pre_input_args: Vec<String>,
    /// Video arguments: filters, presets and quality. They go after the codec.
    pub video_args: Vec<String>,
    /// The file's extension, without the dot.
    pub file_extension: &'static str,
    /// The final compression, done after the recording stops (`-c:v …` and its
    /// arguments); empty when the recording is already written in its final form. The
    /// processor's encoder records with its fastest preset, so the desktop keeps its
    /// pace, and compresses for real afterwards at the lowest priority.
    pub finish_args: Vec<String>,
    /// Who encodes, for the user: "Intel (VA-API)", "Processador".
    pub label: String,
}

/// The encoders listed by `ffmpeg -encoders`, by kind.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Encoders {
    pub video: BTreeSet<String>,
    pub audio: BTreeSet<String>,
}

impl Encoders {
    /// The same list without one video codec (when the test shows it does not work).
    pub fn sem_codec(&self, codec: &str) -> Encoders {
        let mut e = self.clone();
        e.video.remove(codec);
        e
    }
}

/// Every encoder the recorder knows (FFmpeg names), so a name read from the cache
/// becomes a `&'static str`.
const KNOWN: [&str; 13] = [
    "h264_nvenc",
    "hevc_nvenc",
    "av1_nvenc",
    "h264_vaapi",
    "hevc_vaapi",
    "av1_vaapi",
    "h264_qsv",
    "hevc_qsv",
    "av1_qsv",
    "libx264",
    "libvpx-vp9",
    "mpeg4",
    "libx265",
];

fn known(codec: &str) -> Option<&'static str> {
    KNOWN.iter().copied().find(|k| *k == codec)
}

/// The processor's encoders, in order: x264 records fast and compresses after; VP9 and
/// MPEG-4 only on an FFmpeg without x264.
const SOFTWARE: [&str; 3] = ["libx264", "libvpx-vp9", "mpeg4"];

/// Lists the local `ffmpeg`'s encoders (runs a child process).
pub fn detect_encoders() -> Result<Encoders, String> {
    let saida = Command::new("ffmpeg").args(["-hide_banner", "-encoders"]).output().map_err(|e| {
        if e.kind() == ErrorKind::NotFound {
            tr!("O FFmpeg não foi encontrado. Instale-o (ex.: sudo apt install ffmpeg) e tente de novo.").to_string()
        } else {
            format!("{}: {e}", tr!("Não foi possível executar o FFmpeg"))
        }
    })?;
    if !saida.status.success() {
        return Err(tr!("O FFmpeg não conseguiu listar os encoders disponíveis.").to_string());
    }
    Ok(parse_encoders(&String::from_utf8_lossy(&saida.stdout)))
}

/// Reads `ffmpeg -encoders`. Each encoder line starts with six flags (`V` video, `A`
/// audio, ...), then the name. The header and the legend are skipped.
pub fn parse_encoders(saida: &str) -> Encoders {
    let mut encoders = Encoders::default();
    for linha in saida.lines() {
        let mut campos = linha.split_whitespace();
        let (Some(flags), Some(nome)) = (campos.next(), campos.next()) else { continue };
        // The legend reads " V..... = Video": the name is "=", not an encoder.
        if flags.len() != 6 || nome == "=" {
            continue;
        }
        match flags.as_bytes()[0] {
            b'V' => {
                encoders.video.insert(nome.to_string());
            }
            b'A' => {
                encoders.audio.insert(nome.to_string());
            }
            _ => {}
        }
    }
    encoders
}

/// The formats this computer's cards record (H.264 always: the processor records it).
pub fn formats_available(hw: &Hardware) -> Vec<Format> {
    Format::ALL.into_iter().filter(|f| *f == Format::H264 || hw.working.iter().any(|e| e.format() == Some(*f))).collect()
}

/// The hardware encoder that records `format`, the best first (NVENC, VA-API, Quick Sync).
pub fn best_hardware(hw: &Hardware, format: Format) -> Option<&HwEncoder> {
    hw.working
        .iter()
        .filter(|e| e.format() == Some(format) && known(&e.codec).is_some())
        .min_by_key(|e| VideoBackend::of(&e.codec).rank())
}

/// The encoding of a recording: the card first (unless the user chose the processor),
/// in the chosen format or, if no card records it, in H.264; the processor otherwise.
pub fn choose(hw: &Hardware, encoder: EncoderChoice, format: Format, quality: Quality) -> Result<EncoderConfig, String> {
    if encoder != EncoderChoice::Cpu {
        let e = best_hardware(hw, format).or_else(|| best_hardware(hw, Format::H264));
        if let Some(e) = e {
            return Ok(hardware_config(e, quality, &hw.encoders));
        }
    }
    software_config(&hw.encoders, quality)
}

/// The configuration of a hardware encoder that passed the test.
pub fn hardware_config(e: &HwEncoder, quality: Quality, encoders: &Encoders) -> EncoderConfig {
    let codec = known(&e.codec).unwrap_or("h264_vaapi");
    let backend = VideoBackend::of(codec);
    let av1 = Format::of(codec) == Some(Format::Av1);
    let (pre, mut args, pix) = match backend {
        VideoBackend::Nvenc => {
            let cq = quality.pick(if av1 { [26, 30, 36] } else { [21, 25, 30] });
            // NV12 as the card converted it: NVENC takes it with no conversion.
            (vec![], v(&["-preset", "p4", "-rc", "vbr", "-cq", &cq.to_string(), "-b:v", "0"]), None)
        }
        VideoBackend::Vaapi => {
            let qp = quality.pick(if av1 { [84, 100, 120] } else { [21, 25, 30] });
            let node = e.device.as_ref().map(|d| d.display().to_string()).unwrap_or_else(|| "/dev/dri/renderD128".into());
            (v(&["-vaapi_device", &node]), v(&["-vf", "format=nv12,hwupload", "-rc_mode", "CQP", "-qp", &qp.to_string()]), None)
        }
        _ => {
            let q = quality.pick([21, 25, 30]);
            (
                v(&["-init_hw_device", "qsv=hw", "-filter_hw_device", "hw"]),
                v(&["-vf", "format=nv12,hwupload=extra_hw_frames=64", "-preset", "veryfast", "-global_quality", &q.to_string()]),
                None,
            )
        }
    };
    if Format::of(codec) == Some(Format::Hevc) {
        // HEVC in MP4 needs the hvc1 tag to play on Apple and other players.
        args.extend(v(&["-tag:v", "hvc1"]));
    }
    EncoderConfig {
        backend,
        video_codec: codec,
        audio_codec: audio_for(codec, encoders),
        pixel_format: pix,
        pre_input_args: pre,
        video_args: args,
        file_extension: "mp4",
        finish_args: Vec::new(),
        label: format!("{} ({})", e.vendor, backend.name()),
    }
}

/// The processor's encoding: the first of `SOFTWARE` that this FFmpeg has.
pub fn software_config(encoders: &Encoders, quality: Quality) -> Result<EncoderConfig, String> {
    let codec = SOFTWARE
        .into_iter()
        .find(|c| encoders.video.contains(*c))
        .ok_or_else(|| tr!("Nenhum encoder de vídeo utilizável foi encontrado no FFmpeg instalado.").to_string())?;
    let (args, finish) = match codec {
        // The fastest preset, at a higher quality: the real compression comes after the
        // recording stops, at the chosen quality.
        "libx264" => (
            v(&["-preset", "ultrafast", "-tune", "zerolatency", "-crf", "18"]),
            v(&["-c:v", "libx264", "-preset", "medium", "-crf", &quality.pick([20, 23, 28]).to_string(), "-pix_fmt", "yuv420p"]),
        ),
        "libvpx-vp9" => (
            v(&["-deadline", "realtime", "-cpu-used", "8", "-row-mt", "1", "-crf", &quality.pick([28, 32, 38]).to_string(), "-b:v", "0"]),
            vec![],
        ),
        _ => (v(&["-q:v", &quality.pick([3, 5, 8]).to_string()]), vec![]),
    };
    let mkv = codec == "libvpx-vp9";
    Ok(EncoderConfig {
        backend: VideoBackend::Software,
        video_codec: codec,
        audio_codec: audio_for(codec, encoders),
        pixel_format: Some("yuv420p"),
        pre_input_args: vec![],
        video_args: args,
        // VP9 goes in MKV: WebM does not take AAC.
        file_extension: if mkv { "mkv" } else { "mp4" },
        finish_args: finish,
        label: tr!("Processador").to_string(),
    })
}

/// The audio that goes with the video: AAC for H.264/HEVC/AV1/MPEG-4, Opus for VP9.
/// `libmp3lame` is the last resort (FFmpeg has no encoder named `mp3`).
fn audio_for(codec: &str, encoders: &Encoders) -> Option<&'static str> {
    let pref: [&'static str; 3] = if codec == "libvpx-vp9" { ["libopus", "aac", "libmp3lame"] } else { ["aac", "libopus", "libmp3lame"] };
    pref.into_iter().find(|c| encoders.audio.contains(*c))
}

/// The arguments of a short real encoding of `cfg` (NV12 1280×720 from `/dev/zero`, ten
/// frames, to nowhere): listed by FFmpeg does not mean the card encodes it.
pub(crate) fn probe_args(cfg: &EncoderConfig) -> Vec<String> {
    let mut a = v(&["-hide_banner", "-loglevel", "error", "-y"]);
    a.extend(cfg.pre_input_args.iter().cloned());
    a.extend(v(&["-f", "rawvideo", "-pix_fmt", "nv12", "-s", "1280x720", "-r", "30", "-i", "/dev/zero", "-frames:v", "10", "-c:v", cfg.video_codec]));
    a.extend(cfg.video_args.iter().cloned());
    if let Some(pf) = cfg.pixel_format {
        a.extend(v(&["-pix_fmt", pf]));
    }
    a.extend(v(&["-f", "null", "-"]));
    a
}

/// Whether `cfg` encodes on this machine (a real encoding, see `probe_args`).
pub(crate) fn probe(cfg: &EncoderConfig) -> bool {
    Command::new("ffmpeg")
        .args(probe_args(cfg))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The processor's encoding that really works here: each one that fails the test leaves
/// the list and the choice starts again.
pub(crate) fn software_validated(mut encoders: Encoders, quality: Quality) -> Result<EncoderConfig, String> {
    loop {
        let cfg = software_config(&encoders, quality)?;
        if probe(&cfg) {
            return Ok(cfg);
        }
        eprintln!("[recorder] o encoder {} não funciona nesta máquina, tentando outro", cfg.video_codec);
        encoders = encoders.sem_codec(cfg.video_codec);
    }
}

/// Whether a path is a render node of the card (`/dev/dri/renderD128`).
pub fn is_render_node(p: &Path) -> bool {
    p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("renderD"))
}

fn v(itens: &[&str]) -> Vec<String> {
    itens.iter().map(|s| s.to_string()).collect()
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::path::PathBuf;

    const SAIDA: &str = "Encoders:
 V..... = Video
 A..... = Audio
 S..... = Subtitle
 .F.... = Frame-level multithreading
 ------
 V....D h264_vaapi           H.264/AVC (VAAPI) (codec h264)
 V....D h264_nvenc           NVIDIA NVENC H.264 encoder (codec h264)
 V....D libx264              libx264 H.264 / AVC / MPEG-4 AVC (codec h264)
 V....D libvpx-vp9           libvpx VP9 (codec vp9)
 V....D mpeg4                MPEG-4 part 2 (codec mpeg4)
 A....D aac                  AAC (Advanced Audio Coding)
 A....D libopus              libopus Opus
";

    fn hw(working: &[(&str, &str)]) -> Hardware {
        Hardware {
            gpus: vec![],
            encoders: parse_encoders(SAIDA),
            working: working
                .iter()
                .map(|(c, vendor)| HwEncoder {
                    codec: c.to_string(),
                    device: c.ends_with("_vaapi").then(|| PathBuf::from("/dev/dri/renderD128")),
                    vendor: vendor.to_string(),
                })
                .collect(),
        }
    }

    #[test]
    fn parse_ignora_cabecalho_e_legenda() {
        let e = parse_encoders(SAIDA);
        assert!(e.video.contains("libx264"));
        assert!(e.audio.contains("aac"));
        assert!(!e.video.contains("="));
        assert!(!e.video.contains("Encoders:"));
    }

    /// The bug of the audit: x264 came first and the card was never used.
    #[test]
    fn the_card_records_before_the_processor() {
        let c = choose(&hw(&[("h264_vaapi", "Intel")]), EncoderChoice::Auto, Format::H264, Quality::High).unwrap();
        assert_eq!(c.backend, VideoBackend::Vaapi);
        assert_eq!(c.label, "Intel (VA-API)");
        assert!(c.finish_args.is_empty(), "the card writes the final file");
        assert_eq!(c.pre_input_args, ["-vaapi_device", "/dev/dri/renderD128"]);
    }

    #[test]
    fn nvenc_comes_before_vaapi_and_takes_nv12() {
        let c = choose(&hw(&[("h264_vaapi", "Intel"), ("h264_nvenc", "NVIDIA")]), EncoderChoice::Auto, Format::H264, Quality::High).unwrap();
        assert_eq!(c.video_codec, "h264_nvenc");
        assert_eq!(c.pixel_format, None, "no conversion on the processor");
        assert!(c.video_args.windows(2).any(|w| w == ["-cq", "21"]));
    }

    #[test]
    fn without_a_working_card_the_processor_records() {
        let c = choose(&hw(&[]), EncoderChoice::Auto, Format::Hevc, Quality::Medium).unwrap();
        assert_eq!(c.video_codec, "libx264");
        assert_eq!(c.label, tr!("Processador"));
        assert!(c.video_args.windows(2).any(|w| w == ["-preset", "ultrafast"]));
        assert!(c.finish_args.windows(2).any(|w| w == ["-crf", "23"]));
    }

    #[test]
    fn the_processor_when_chosen_and_h264_for_a_format_the_card_lacks() {
        let h = hw(&[("h264_vaapi", "Intel"), ("hevc_vaapi", "Intel")]);
        assert_eq!(choose(&h, EncoderChoice::Cpu, Format::Hevc, Quality::High).unwrap().video_codec, "libx264");
        assert_eq!(choose(&h, EncoderChoice::Auto, Format::Av1, Quality::High).unwrap().video_codec, "h264_vaapi");
        let c = choose(&h, EncoderChoice::Gpu, Format::Hevc, Quality::Small).unwrap();
        assert_eq!(c.video_codec, "hevc_vaapi");
        assert!(c.video_args.windows(2).any(|w| w == ["-tag:v", "hvc1"]));
        assert!(c.video_args.windows(2).any(|w| w == ["-qp", "30"]));
        assert_eq!(formats_available(&h), [Format::H264, Format::Hevc]);
    }

    #[test]
    fn the_quality_scale_reaches_every_encoder() {
        for (q, crf, cq) in [(Quality::High, "20", "21"), (Quality::Medium, "23", "25"), (Quality::Small, "28", "30")] {
            let sw = choose(&hw(&[]), EncoderChoice::Auto, Format::H264, q).unwrap();
            assert!(sw.finish_args.iter().any(|a| a == crf), "{q:?}");
            let nv = choose(&hw(&[("hevc_nvenc", "NVIDIA")]), EncoderChoice::Auto, Format::Hevc, q).unwrap();
            assert!(nv.video_args.iter().any(|a| a == cq), "{q:?}");
        }
    }

    #[test]
    fn vp9_goes_in_mkv_with_opus() {
        let enc = parse_encoders("V....D libvpx-vp9  x\nA....D libopus  x\nA....D aac  x\n");
        let c = software_config(&enc, Quality::High).unwrap();
        assert_eq!(c.audio_codec, Some("libopus"));
        assert_eq!(c.file_extension, "mkv");
    }

    #[test]
    fn mp3_usa_o_encoder_libmp3lame() {
        let c = software_config(&parse_encoders("V....D libx264  x\nA....D libmp3lame  x\n"), Quality::High).unwrap();
        assert_eq!(c.audio_codec, Some("libmp3lame"));
    }

    #[test]
    fn sem_encoder_de_video_da_erro() {
        assert!(software_config(&parse_encoders("A....D aac  x\n"), Quality::High).is_err());
    }

    #[test]
    fn the_probe_encodes_nv12_like_the_recording() {
        let c = choose(&hw(&[("h264_vaapi", "Intel")]), EncoderChoice::Auto, Format::H264, Quality::High).unwrap();
        let a = probe_args(&c);
        assert!(a.windows(2).any(|w| w == ["-pix_fmt", "nv12"]));
        assert!(a.windows(2).any(|w| w == ["-s", "1280x720"]));
    }
}
