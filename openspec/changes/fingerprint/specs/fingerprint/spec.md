## ADDED Requirements

### Requirement: Enrolling a finger
Preferências ▸ Segurança SHALL enroll a fingerprint after confirming the account password. The person SHALL choose the
finger and touch the reader several times. The drawing of a fingerprint SHALL be colored in proportion to the good readings,
and a bad reading SHALL say what to do without advancing.

#### Scenario: A complete enrollment
- **WHEN** the person confirms the password, chooses the right index finger and touches and lifts it as asked
- **THEN** the drawing gains color at each good reading, is full at the last one, and the finger shows as enrolled

#### Scenario: A bad reading
- **WHEN** the finger is moved too fast or is off the center
- **THEN** a phrase says how to place it again and the color of the drawing does not change

#### Scenario: Giving up halfway
- **WHEN** the person cancels before the last reading
- **THEN** no finger is added and the reader is free for other uses

#### Scenario: The reader goes away
- **WHEN** the reader is disconnected during the enrollment
- **THEN** the window says so, and the fingers enrolled before are kept

### Requirement: Several fingers
An account SHALL be able to have more than one finger, up to the limit of the reader, and to remove each one.

#### Scenario: Another finger
- **WHEN** an enrollment ends and the person clicks "Adicionar outro dedo"
- **THEN** a new enrollment starts without asking for the password again, with the fingers already enrolled unavailable

#### Scenario: The same finger again
- **WHEN** the person enrolls, under another name, a finger that is already enrolled and the reader reports it
- **THEN** the window says the finger is already enrolled and adds nothing

#### Scenario: Removing the last finger
- **WHEN** the person confirms the password and removes the only finger
- **THEN** every screen goes back to asking for the password

### Requirement: Testing the fingerprint
With a finger enrolled, a "Testar Impressão Digital…" button SHALL open a window that asks for a finger and tells whether it
was recognized. The test SHALL NOT authorize anything.

#### Scenario: Recognized
- **WHEN** the person touches the reader with an enrolled finger
- **THEN** the drawing turns green and the window tells which finger it was, when the reader informs it

#### Scenario: Not recognized
- **WHEN** another finger is used
- **THEN** the drawing shakes, the window says it was not recognized, and the person can try again

### Requirement: Fingerprint in the login screen
After choosing a user with a finger enrolled, the login screen SHALL show the drawing of a fingerprint in the place of the
password field, waiting for the finger, with a "Usar a senha" button.

#### Scenario: Entering with the finger
- **WHEN** the person chooses the user and touches the reader with an enrolled finger
- **THEN** the session starts without a password being typed

#### Scenario: Using the password
- **WHEN** the person clicks "Usar a senha"
- **THEN** the password field shows with the focus within 1 second, and the password enters

#### Scenario: A user without fingers
- **WHEN** the chosen user has no finger enrolled
- **THEN** the password field shows, as before this change

#### Scenario: Waiting a long time
- **WHEN** nobody touches the reader for 5 minutes
- **THEN** the screen is still waiting for the finger, and touching it enters

### Requirement: Fingerprint in the lock screen
The lock screen SHALL accept an enrolled finger, showing the drawing in the place of the password field, with "Usar a
senha". Typing SHALL also change to the password, keeping the first character.

#### Scenario: Back from sleep
- **WHEN** the computer wakes up locked and the person touches the reader
- **THEN** the session is unlocked

#### Scenario: Typing right away
- **WHEN** the person starts typing the password with the drawing on the screen
- **THEN** the password field shows with what was typed

### Requirement: Fingerprint in the password windows
With a finger enrolled, every graphical request for the account password SHALL open a small window asking for the finger, with
"Usar a senha" and "Cancelar". The exceptions SHALL be only: enrolling or removing a finger, changing the password, unlocking
the keychain, passwords that are not of the account (Wi-Fi, mail), an administrator account of another person with no
finger, and the reader in use by another program. The drawing SHALL come first, even while the reader is being turned on:
the password field SHALL NOT show before it. A finger on the reader SHALL show that it is being read, and a recognized one
SHALL show it (green, "Digital reconhecida") before the window closes.

#### Scenario: A slow reader
- **WHEN** the reader takes a while to turn on
- **THEN** the window already shows the drawing, and not the password

#### Scenario: A program of the system
- **WHEN** a program asks for administrator permission through polkit
- **THEN** the small window asks for the finger, and an enrolled one authorizes the request

#### Scenario: An app of Glove
- **WHEN** the person installs an app in the Central de Apps
- **THEN** a single window asks for the finger, and the installation runs to the end

#### Scenario: Three wrong fingers
- **WHEN** three readings are not recognized
- **THEN** the window changes to the password

### Requirement: The password always works
The password SHALL work in every screen, whatever the state of the reader. A failure of the reader, the service or the driver
SHALL lead to the password field and never to a refusal. A remote session (SSH) SHALL NOT ask for a finger.

#### Scenario: The service is stopped
- **WHEN** the fingerprint service does not answer
- **THEN** the login, the lock and the password windows ask for the password

#### Scenario: Remote access
- **WHEN** the person enters by SSH and uses sudo
- **THEN** only the password is asked

### Requirement: Only the system authorizes
Access SHALL be granted only by the process that has the power to grant it: greetd, polkit and sudo through PAM, and the
compositor for its own lock screen, each asking the fingerprint service itself. No window SHALL authorize by its own
result, and Glove SHALL NOT read or store images or templates of fingerprints. In polkit and sudo a finger SHALL serve only
the account that is asking, active at the screen of this computer and not in a remote session.

#### Scenario: A false window
- **WHEN** a program of the user pretends that the fingerprint was recognized
- **THEN** the login, polkit and sudo grant nothing

### Requirement: Fingerprint in the terminal
In a terminal of the local graphical session, `sudo` SHALL accept, in the same line of text, an enrolled finger or the
typed password. Ctrl+C SHALL give up, as in any command. No window is shown. From a remote session, only the password SHALL serve.

#### Scenario: sudo with the finger
- **WHEN** the person runs sudo and touches the reader
- **THEN** the command runs without a password being typed

#### Scenario: A script with the password in the input
- **WHEN** a program runs `sudo -S` with the password in the input
- **THEN** it works without waiting for the reader

### Requirement: Measured quality
The change SHALL be ready only when the targets are measured: the password field within 0.3 s in the windows and the lock and
1 s in the login; the animation drawn by the GPU, with no work of the CPU in a still frame; and, on the ThinkPad L14 with the
driver installed, at least 18 of 20 touches accepted at the first try and none of 20 touches of a finger not enrolled.

#### Scenario: The report
- **WHEN** the change is closed
- **THEN** the report has the numbers of each target, measured with the tools named in the design
