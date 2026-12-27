# Fontes

Endereços conferidos em 27/12/2026 (todos responderam 200).

## Os modelos que inspiram (a tela descrita num arquivo, os ids e o Glove Forms à parte)
- FXML do JavaFX (a tela em XML, os ids, os eventos pelo nome):
  https://openjfx.io/javadoc/21/javafx.fxml/javafx/fxml/doc-files/introduction_to_fxml.html
- CSS do JavaFX (o estilo à parte, as classes, os estados): https://openjfx.io/javadoc/21/javafx.graphics/javafx/scene/doc-files/cssref.html
- Scene Builder (o Glove Forms como app à parte que só grava o FXML): https://gluonhq.com/products/scene-builder/
- Layouts do Android em XML (ids, atributos, o editor com Código/Dividido/Desenho):
  https://developer.android.com/develop/ui/views/layout/declaring-layout
- Temas e estilos do Android (as variáveis do tema, os estilos herdados): https://developer.android.com/develop/ui/views/theming/themes
- Lazarus (o RAD clássico: a paleta, o inspetor de objetos, o formulário ao lado do código):
  https://www.lazarus-ide.org/ e https://wiki.freepascal.org/Lazarus_Documentation

## O protocolo entre a tela e o backend
- JSON-RPC 2.0 (a forma das mensagens): https://www.jsonrpc.org/specification
- Language Server Protocol (o modelo de um processo à parte falando por stdio ou socket, que o gcode já usa):
  https://microsoft.github.io/language-server-protocol/

## Alternativas de formato estudadas
- KDL (mais enxuto que o XML; ficou de fora: o XML é o que quem vem do Java e do Android já conhece, e o gcode
  já tem a gramática e as cores dele): https://kdl.dev/

## Código de referência no Glove
- glove-ui (`ui/crates/ui`): os widgets em modo imediato, `Ui::area`, os temas (`glove_paint::theme`) e o
  desenho na GPU, que o carregador usa sem nada novo por baixo.
- Glove Code: o editor, o tree-sitter do XML, a prévia do Markdown (o modelo da prévia ao lado), o LSP.
