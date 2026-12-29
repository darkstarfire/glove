## ADDED Requirements

### Requirement: A device as one more screen
The compositor SHALL create a virtual output, shown in the browser of a paired device, and SHALL bring its windows back to the
main screen when the device goes away.

#### Scenario: O aparelho sai
- **WHEN** o aparelho desconecta
- **THEN** as janelas daquela tela voltam para a principal em menos de 1 s

### Requirement: The screen of another Glove only with consent
No frame SHALL leave a computer before the person on it accepts, in each session.

#### Scenario: Sem o aceite
- **WHEN** o pedido é recusado ou ignorado
- **THEN** nenhum quadro sai, e o teclado e o mouse continuam
