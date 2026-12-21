## ADDED Requirements

### Requirement: A game can lock and confine the mouse
The compositor SHALL offer `zwp_pointer_constraints_v1` and `zwp_relative_pointer_manager_v1`. While a lock is
active on the focused surface, the pointer SHALL NOT move on the screen and every mouse movement SHALL reach the
client as relative motion (accelerated and unaccelerated). While a confinement is active, the pointer SHALL stay
inside the confined region. A lock or confinement SHALL end when the window loses focus, is minimized, when
Exposé or the app switcher opens, and when the user presses Super+Esc. The first lock of each app SHALL show a
notice "Super+Esc solta o mouse".

#### Scenario: Looking around in a first-person game
- **WHEN** the game locks the pointer and the user moves the mouse 500 points to the right
- **THEN** the game receives relative motion adding up to 500 points (±1) and the pointer stays where it was

#### Scenario: Getting the mouse back
- **WHEN** the pointer is locked and the user presses Super+Esc
- **THEN** the lock ends within one frame, the notice "O mouse está livre" appears and the pointer moves again

#### Scenario: Switching windows
- **WHEN** the pointer is locked and the user switches to another window with Alt+Tab
- **THEN** the lock ends, and comes back when the game gets the focus again (persistent lifetime)

### Requirement: A game can receive the system shortcuts
The compositor SHALL offer `zwp_keyboard_shortcuts_inhibit_manager_v1` and `zwp_xwayland_keyboard_grab_manager_v1`.
A fullscreen window that asks SHALL receive every key, Super and Alt+Tab included, except Super+Esc,
Ctrl+Alt+Delete and the volume and brightness keys. A window that is not fullscreen SHALL get the inhibition only
after the user accepts it in an alert window of its own. Super+Esc SHALL always end the inhibition.

#### Scenario: Super in a fullscreen game
- **WHEN** a fullscreen game inhibits shortcuts and the user presses Super
- **THEN** the game receives the key and Quick Search does not open

#### Scenario: A window asks
- **WHEN** a window that is not fullscreen asks to inhibit shortcuts
- **THEN** an alert window asks the user, and the shortcuts are only passed on after "Permitir"

### Requirement: An app can keep the screen awake
The compositor SHALL offer `zwp_idle_inhibit_manager_v1`. While an inhibitor exists on a visible surface, the
screen SHALL NOT turn off, the screen saver SHALL NOT start and the session SHALL NOT lock by idle time.

#### Scenario: A long cutscene
- **WHEN** a game holds an idle inhibitor and the user does not touch the mouse or keyboard past the screen saver
  time
- **THEN** the screen saver does not start; it starts the usual time after the inhibitor is destroyed

### Requirement: Clients know when frames are shown
The compositor SHALL offer `wp_presentation` (CLOCK_MONOTONIC), `wp_fifo_manager_v1`, `wp_commit_timing_manager_v1`
and `wp_content_type_manager_v1`. On DRM every presented frame SHALL get `presented` with the vblank time and
sequence and the flags VSYNC, HW_CLOCK and HW_COMPLETION (ZERO_COPY when scanned out directly). A frame that was
never shown SHALL get `discarded`.

#### Scenario: Feedback for every frame
- **WHEN** the probe sends 300 frames with presentation feedback
- **THEN** at least 297 of them get `presented` or `discarded`, never neither, with times that grow

### Requirement: Explicit sync where the GPU supports it
The compositor SHALL offer `wp_linux_drm_syncobj_manager_v1` exactly when the render device supports syncobj
eventfd, SHALL wait for the acquire point before using a buffer and SHALL signal the release point when it is done
with it. When the device does not support it (the NVIDIA 550 driver), the global SHALL NOT exist and the session
log SHALL say why, once.

#### Scenario: NVIDIA with driver 550
- **WHEN** the session starts on the GTX 1080 with driver 550
- **THEN** `wayland-info` does not list `wp_linux_drm_syncobj_manager_v1` and the log says the driver lacks it

### Requirement: Fullscreen games go straight to the screen
A fullscreen, opaque window with nothing over it and a buffer the primary plane accepts SHALL be scanned out
directly, without composition. On NVIDIA this SHALL only happen when the surface uses explicit sync. The session
log SHALL record when each screen enters and leaves direct scanout, with the reason. `GLOVE_NO_SCANOUT=1` SHALL keep
turning it off.

#### Scenario: vkcube in fullscreen
- **WHEN** vkcube runs fullscreen on a GPU with explicit sync and nothing is over it
- **THEN** the log says the screen is in direct scanout, and when a menu opens over it, that it is composed again

### Requirement: Variable refresh and tearing for games
On screens that support it, variable refresh SHALL be on only while the top window is fullscreen and marked as a
game or video (content type, or a game known by the compositor), and off on the desktop. Preferências ▸ Telas SHALL
offer "Desligada" and "Em jogos e vídeos em tela cheia" (default). The compositor SHALL offer
`wp_tearing_control_manager_v1`; with the async hint and direct scanout, page flips SHALL be asynchronous when the
driver supports it, and the hint SHALL be ignored otherwise.

#### Scenario: VRR follows the game
- **WHEN** a game goes fullscreen on a FreeSync screen with the option on
- **THEN** the log says VRR is on for that screen, and off again when the game leaves fullscreen

### Requirement: Measured targets
The change SHALL be checked by tools that do not depend on its code: `wayland-info` lists each new global at the
version in the design; the `game-probe` client measures relative motion (≥ 99% of the sent movement, ±1 point),
locking (the pointer does not move), shortcut inhibition, idle inhibition and presentation feedback (≥ 99% of
frames answered); the compositor tests, the hidden session, `cpu-audit` and `gpu-audit` show no regression; the
hardware phases (sync, scanout, VRR, tearing) are confirmed by the user on their machine from the session log.

#### Scenario: The hidden session run
- **WHEN** the phase's check script runs the probe in the hidden session
- **THEN** its report meets every target of the phase and the compositor tests pass

### Requirement: Games ship with the system
The Glove OS image SHALL enable i386 and SHALL bring Steam (`steam-installer`), `gamemode`, `mangohud` and
`vulkan-tools`, or offer Steam in the installer if the image grows past what the CI accepts. While a fullscreen
game is on top, the compositor SHALL skip window animations, hold notifications and start `gamemode` when present.
Help SHALL have a "Jogos" page (pt and en).

#### Scenario: Steam on a fresh install
- **WHEN** the user installs Glove OS from the ISO and opens Steam from All Apps
- **THEN** Steam starts (its 32-bit libraries are there) and a Proton game runs in fullscreen
