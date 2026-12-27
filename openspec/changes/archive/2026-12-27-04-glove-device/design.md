# Design: Criar o Glove Device


## Escopo

`glove-device` não é um projeto de drivers. Drivers continuam no kernel Linux. O componente deve fornecer integração, abstração ou políticas específicas do Glove quando o inventário demonstrar necessidade.

## Fontes e interfaces

Avaliar netlink uevents, sysfs, devtmpfs, udev/libudev, D-Bus e APIs já usadas pelo desktop. Preferir interfaces documentadas e evitar parsing frágil de saída de comandos.

## Modelo

- Identidade estável quando fornecida pelo sistema.
- Tipo/classe, propriedades, estado e origem do evento.
- Eventos add/change/remove com tolerância a duplicidade.
- Política de autorização delegada a mecanismos existentes (polkit/PAM ou equivalente).
- API para consumidores do Glove, sem conceder acesso privilegiado implicitamente.

## Não objetivos

- Não escrever drivers.
- Não substituir udev automaticamente.
- Não criar uma segunda autoridade concorrente para dispositivos.
- Não mover lógica existente do compositor ou aplicativos sem justificativa e plano de migração.
