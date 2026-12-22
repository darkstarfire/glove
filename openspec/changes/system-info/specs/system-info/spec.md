## ADDED Requirements

### Requirement: More Info opens System Information
The "Mais Informações…" button of About This Computer SHALL open System Information, not Activity Monitor.

#### Scenario: Opening from About
- **WHEN** the user clicks "Mais Informações…"
- **THEN** the System Information window opens on Hardware

### Requirement: Each section tells everything the system can read
System Information SHALL show, on Linux, the sections Hardware, Memória, Gráficos, Monitores, Armazenamento, Rede,
Bluetooth, USB, Áudio, Entrada, Sensores, Energia and Software, with the facts listed in the design. A fact the
system cannot read SHALL show "—". The detail area SHALL scroll when the facts do not fit.

#### Scenario: The graphics card
- **WHEN** the user opens Gráficos on a computer with a NVIDIA card and driver 550
- **THEN** the card shows its name, "Driver: nvidia 550.163.01", the video memory, the PCIe link, the
  temperature and "Sincronia explícita: não"

#### Scenario: A monitor
- **WHEN** the user opens Monitores with a 4K monitor at 150%
- **THEN** it shows the monitor's name from its EDID, its size in inches, "3840 × 2160 a 60 Hz" and the scale

### Requirement: Each section offers what can be installed for it
On Debian, a section SHALL list the extras that belong to it (the Welcome catalog) as "Instalado" or with an
"Instalar…" button that installs them with the administrator password once, in a window of its own.

#### Scenario: Codecs from Áudio
- **WHEN** the codecs are not installed and the user clicks "Instalar…" in Áudio
- **THEN** the codecs are installed and the row says "Instalado"

### Requirement: The newest NVIDIA driver can be used and undone
On Debian with a NVIDIA card, Gráficos SHALL offer "Usar o driver mais recente da NVIDIA", which installs the
newest driver series that supports the card from NVIDIA's apt repository, pinned to that series and only for the
NVIDIA packages, and "Voltar ao driver do Debian", which undoes it. When the graphical session does not start
after the change, the system SHALL go back to the previous driver by itself.

#### Scenario: A GTX 1080
- **WHEN** the user chooses the newest driver on a GTX 1080 (Pascal)
- **THEN** the 580 series is installed from NVIDIA's debian12 repository and the 590 series is never offered
