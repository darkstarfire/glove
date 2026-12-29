## ADDED Requirements

### Requirement: The password in the Security pane
Preferências ▸ Segurança SHALL let the person create a password (an account without one) and change it, asking for the
current one. The password button of Contas SHALL lead to it.

#### Scenario: Changing the password
- **WHEN** the person types the current password and the new one twice
- **THEN** the new password works in the login, the lock and as administrator, and the enrolled fingers still work

#### Scenario: The current password is wrong
- **WHEN** the current password does not match
- **THEN** nothing changes and the window says so

#### Scenario: An account without a password
- **WHEN** the account has no password
- **THEN** the button is "Criar Senha…" and does not ask for a current one

### Requirement: The fingerprint section
Preferências ▸ Segurança SHALL have an "Impressão Digital" section that shows the state of the reader, the enrolled fingers and
the buttons to add, remove and test. A finger SHALL only be enrolled in an account with a password.

#### Scenario: No reader
- **WHEN** the computer has no fingerprint reader
- **THEN** the section does not show

#### Scenario: A reader without a driver
- **WHEN** a known reader is connected but the system has no driver for it
- **THEN** the section names the reader and says that the driver is missing, and Glove does not change the reader

#### Scenario: A Goodix reader of the community driver
- **WHEN** the reader is a Goodix 27c6:55b4, 5584 or 55a4 without its driver
- **THEN** the section offers to install the driver, and the installer of Glove OS already installs it, without Internet

#### Scenario: A reader still paired with Windows
- **WHEN** that reader has the key of Windows
- **THEN** "Preparar o Leitor…" writes the key of the driver only after a warning that the pairing with Windows is lost for
  good, a confirmation and the password; the firmware is never written, and with a firmware where it was not proved nothing is

#### Scenario: The service is not installed
- **WHEN** fprintd is not installed
- **THEN** the section offers to install it, asking for the password once
