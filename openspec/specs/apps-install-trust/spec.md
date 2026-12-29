# apps-install-trust Specification

## Purpose
Instalar e desinstalar apps com confiança, e a sessão que continua depois de um erro. Arquivado de `apps-install-trust` (0.15.205).

## Requirements

### Requirement: Programs from outside ask before running
A double click on an ELF program or a `.desktop` launcher that is not from an installed app SHALL show a question
with "Sempre confiar neste aplicativo" before running it. A program SHALL NOT be opened in another app (a browser).

#### Scenario: A downloaded program
- **WHEN** the user double-clicks a program downloaded to Downloads
- **THEN** a window asks whether to open it, and nothing runs until Abrir is clicked

#### Scenario: Always trusting
- **WHEN** the user checks "Sempre confiar neste aplicativo" and clicks Abrir
- **THEN** the program runs, and the next double click runs it without asking

#### Scenario: The file changed
- **WHEN** a trusted program is replaced by another file with the same name
- **THEN** the next double click asks again

### Requirement: Get Info shows the trust
Get Info of a program or launcher SHALL show "Confiar neste aplicativo", which the user can uncheck or check.

#### Scenario: Taking the trust back
- **WHEN** the user unchecks "Confiar neste aplicativo" in Get Info
- **THEN** the next double click asks again

### Requirement: Installing by dropping
The installer window SHALL show the icon, an arrow and the Applications folder, without the name under the icon and
without Install or Close buttons. Dropping the icon on the folder SHALL install, with a progress bar. For an
AppImage, the only button SHALL be "Abrir sem Instalar".

#### Scenario: An AppImage
- **WHEN** the user drops the AppImage icon on Applications
- **THEN** a progress bar fills, and the app shows in All Apps outside any folder

#### Scenario: A Debian package
- **WHEN** the user double-clicks a `.deb` and drops its icon on Applications
- **THEN** the password is asked once, the package and its dependencies are installed with a progress bar

### Requirement: Uninstalling from All Apps
All Apps SHALL offer "Excluir" on the right click of an app that is not part of Glove, and a Trash at the top while an
app is dragged in edit mode. Either SHALL ask, ask the password when the app is part of the system, and remove it.

#### Scenario: Dropping on the Trash
- **WHEN** the user drags an installed app to the Trash at the top in edit mode and confirms with the password
- **THEN** the package is removed and the app leaves All Apps
