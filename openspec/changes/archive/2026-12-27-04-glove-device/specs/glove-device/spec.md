# Delta for glove-device

## ADDED Requirements

### Requirement: Linux device integration

Glove Device MUST consumir mecanismos estabelecidos do Linux para descoberta e eventos de dispositivos, salvo justificativa documentada.

#### Scenario: Expected behavior

Quando um dispositivo for conectado ou removido, o evento deve ser refletido sem depender de polling contínuo desnecessário.

### Requirement: Device policy

O componente MUST separar descoberta de hardware, política de acesso e apresentação para aplicativos.

#### Scenario: Expected behavior

Um aplicativo sem privilégio MUST NOT obter acesso administrativo apenas por receber metadados de um dispositivo.

### Requirement: Hotplug resilience

O sistema MUST tolerar eventos duplicados, fora de ordem, dispositivos ausentes e remoção durante operação.

#### Scenario: Expected behavior

Quando um dispositivo desaparecer durante uma operação, os consumidores devem receber estado de erro ou remoção consistente.

