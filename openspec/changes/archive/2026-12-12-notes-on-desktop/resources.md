# Fontes

## Código atual

- O app hoje: `crates/notes/src/main.rs`. É uma janela comum, `app_id` `glove.Notes`, com os arquivos `~/.local/share/glove/notes/<n>.txt` e `<n>.color`, e um socket `glove-notes.sock` para manter uma instância só.
- Texto rico do Glove Writer:
  - documento: `crates/editor/src/rich.rs`;
  - RTF: `crates/editor/src/rtf.rs` (`write`, `read_doc`);
  - área de edição: `crates/editor/src/view.rs` (`DocView`, modo ajustado à janela, camadas de ladrilhos `scroll_layer`).
- Compositor:
  - colocação: `crates/compositor/src/shell.rs` (`place_new_window`, `window_info`, `canonical_app_id`);
  - arrasto: `crates/compositor/src/grabs/move_grab.rs`;
  - mesas virtuais: `crates/compositor/src/mesas.rs`;
  - Exposé: `crates/compositor/src/expose.rs`;
  - troca de janelas: `crates/compositor/src/switcher.rs`;
  - início da sessão: `crates/compositor/src/startup.rs`.
- Desenho pela GPU: `ui/crates/paint/src/chrome.rs` (`gpu_canvas`), `ui/crates/paint/src/gpu.rs` (`GCmd`). O teste parecido para o Launchpad é `launchpad_pieces_are_gpu`, em `crates/compositor/src/grade.rs`.
- Referência visual do Stickies do Mac OS X 10.4: `referencias/`.

## Externas (conferidas em 12/12/2026)

- Especificação RTF 1.5 (cópia pública): https://www.biblioscape.com/rtf15_spec.htm — o leitor e o gravador do Writer já seguem o formato; a nota só usa o que ele já entende
- Protocolo xdg-shell (`app_id`): https://wayland.app/protocols/xdg-shell
