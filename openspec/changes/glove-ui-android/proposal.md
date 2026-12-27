## Why

O Glove Forms faz a tela de um app num `.gform` e o código fala com ela pelos ids. Hoje essa tela só
roda no Glove, porque o glove-ui só abre janelas no Wayland. Quem fizer um app no Glove (um cadastro,
um controle remoto, um painel) e quiser levá-lo ao celular precisa refazer tudo noutro kit.

O Android tem EGL e OpenGL ES, os mesmos que o glove-ui já usa para pintar na GPU. A pintura pode ser
quase a mesma, e a parte nova fica na janela, no toque e no ciclo de vida do app.

O celular também é a outra ponta natural do nearby-devices: um app Glove Forms no celular conversando
com o Glove do PC.

**Estado: proposta, para depois.** A ordem combinada em 27/12/2026 é:
1. a base: o RAD do glove-ui (Glove Forms) e o boot prontos;
2. o nearby-devices;
3. a globalização do código;
4. esta proposta.

## What Changes

1. **Backend Android no glove-ui**:
   - a superfície da `NativeActivity`, pelo crate `android-activity`;
   - EGL e GLES no `ANativeWindow`;
   - o toque como ponteiro, com rolagem por arrasto e inércia;
   - o teclado virtual nos campos de texto;
   - a densidade da tela como a escala;
   - pausar e voltar sem perder o estado.
2. **Perfil de toque no `.gform`**: `<tela toque="sim">`, ou automático no Android. O carregador
   aumenta os alvos (no mínimo 48 dp), o espaçamento e a fonte, sem mudar o arquivo.
3. **APK pelo gcode**: um tipo "App para Android (Glove Forms)" no Novo Projeto, e o comando
   "Gerar APK".
   - Por baixo, o `cargo-apk` ou o `xbuild`.
   - O gcode instala o SDK e o NDK do Android, como já faz com o Spring, e assina com uma chave de
     depuração; a chave de publicação fica num diálogo próprio.
4. **(Opcional, depois) Ponte para outras linguagens**:
   - uma ABI de C exportada pelo próprio Rust (`extern "C"`), sem código em C;
   - para o Java pelo Panama (FFM, Java 22+) ou pelo JNI;
   - ou o UniFFI, para Kotlin, Swift e Python;
   - assim um app Java também usa o glove-ui e o mesmo `.gform`.

## Critérios de aceite

- O exemplo `cadastro.gform` abre num celular Android 10 ou mais novo, a 60 quadros por segundo ao
  rolar, pintando na GPU, sem nenhuma linha diferente no `.gform` nem no código do app.
- Todo alvo de toque mede pelo menos 48 dp no perfil de toque.
- O teclado virtual abre ao tocar num campo e não cobre o campo.
- O app volta do segundo plano com o texto digitado intacto.
- "Gerar APK" num projeto novo, sem nada do Android instalado, termina com um `.apk` que instala em
  menos de 10 minutos de download e compilação numa conexão de 50 Mb/s.

## Fora do escopo

- iOS.
- Publicação na Play Store, que exige a conta do desenvolvedor.
- Os apps do Glove (Arquivos, Preferências…) no Android.
- Um "Glove para Android" como launcher.
- Os widgets do Android, as notificações e o acesso a câmera, GPS e sensores. Podem vir numa
  proposta depois.
