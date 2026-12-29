## ADDED Requirements

### Requirement: A device as one more screen
The compositor SHALL create a virtual output, shown in the browser of a paired device, and SHALL bring its windows back to the
main screen when the device goes away.

#### Scenario: O aparelho sai
- **WHEN** o aparelho desconecta
- **THEN** as janelas daquela tela voltam para a principal em menos de 1 s

### Requirement: The desk of another Glove at the size of the monitor in use
While a computer controls another one with its desk shown, the controlled one SHALL draw its desk at the resolution and scale of
the monitor where it is shown, and SHALL put its windows back when the control ends.

#### Scenario: De um monitor 4K
- **WHEN** a pessoa está num computador com monitor 4K e passa a seta para outro, de tela 1080p
- **THEN** a mesa do outro aparece desenhada em 4K, e não esticada

#### Scenario: De uma tela 1080p
- **WHEN** a pessoa está numa tela 1080p e passa a seta para um computador com monitor 4K
- **THEN** a mesa dele aparece desenhada em 1080p, com o texto no tamanho normal

#### Scenario: Voltar
- **WHEN** a seta volta
- **THEN** o vídeo acaba em menos de 1 s, e as janelas do outro voltam ao lugar e ao tamanho de antes

### Requirement: The screen of another Glove only with consent
No frame SHALL leave a computer for a device that the person did not allow on that computer. No device is allowed at first. The
lock screen and password windows SHALL NOT be shown unless the option for them is on.

#### Scenario: Sem a permissão
- **WHEN** a seta passa para um computador que não permitiu mostrar a mesa
- **THEN** nenhum quadro sai, e o teclado e o mouse continuam
