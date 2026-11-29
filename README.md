# Bolha

Uma bolha grande de cromo líquido que reage ao movimento captado pela câmera. Feita com
[Rune](https://github.com/anomalyco/rune) (Rust → WebAssembly, renderizado em WebGPU).

- Onde você se mexe, a bolha estica lóbulos naquela direção e o corpo inteiro se inclina.
- Movimentos bruscos fazem a superfície tremer como gelatina.
- O cromo reflete a imagem da câmera, espelhada como num espelho de verdade.
- Sem câmera, o mouse ou o toque mexem a bolha. Antes de qualquer entrada, ela se move sozinha.
- O mouse (ou o dedo, enquanto toca) atrai a bolha como uma gravidade suave: ela acelera, passa
  um pouco do ponto e se acomoda embaixo dele, esticando-se na direção em que desliza.
- No celular, o acelerômetro faz a tela virar uma mesa inclinável: a gota escorre ladeira abaixo
  e quica de leve nas bordas.
- As forças que puxam a gota também a deformam: ela se estica e cria um bojo na direção do puxão.
- No canto superior direito: tela cheia (`F`), esconder a interface (`H`) e configurações.
- O painel de configurações ajusta tamanho, viscosidade, gelatina, deformação, quique, cada força
  (cada uma pode ser desligada), câmera, reflexo, cor do metal e arco-íris, e tem predefinições.
  Tudo fica salvo no `localStorage`.
- Reage ao som do microfone, do computador (Chrome/Edge no desktop: compartilhe uma aba ou a tela
  marcando "Compartilhar áudio") ou do vídeo de fundo: pulsa com os graves, treme nas batidas, a
  borda dança com os médios e brilha com os agudos. Cada reação liga/desliga e tem força própria.
- Várias bolhas: um clique ou toque rápido divide a bolha mais próxima. As gotas se fundem ao
  encostar (ou colidem como bolinhas de gude), podem conservar o volume, voltar para a mãe depois
  de um tempo, e reações bruscas (batidas, movimentos fortes, pancadas na parede) podem soltar
  gotas sozinhas. "Juntar todas" chama todas de volta.
- Formatos para a bolha principal: formas prontas (coração, estrela, gota, lua, raio, flor, gato,
  sorriso, nota, losango, mais, anel), texto com fonte escolhida, ou uma imagem sua (PNG/SVG pelo
  contorno transparente; fotos sem transparência são separadas pelo brilho). A forma é "inflada"
  como um balão cromado, pode ser misturada com o círculo, escalada, girada e girar sozinha.
- Filtros: bloom, aberração cromática, granulado, vinheta, saturação, linhas de TV, pixelado e
  pôster, com visuais prontos (Cinema, Sonho, Fliperama, Filme antigo). Com todos zerados a bolha
  é desenhada direto, sem custo extra.
- Fundo com foto ou vídeo seu: fica guardado só no navegador (IndexedDB), sem hospedagem. Sem
  câmera, o cromo reflete esse fundo.

## Rodar agora

A pasta `dist/` já vem compilada. Dê dois cliques em `servir.bat` (precisa de Python) ou rode:

```
python servir.py
```

O endereço `http://localhost:8000` abre sozinho. Permita a câmera quando o navegador pedir.
Use Chrome ou Edge atualizados (WebGPU, ou WebGL2 onde não houver).

Outra porta, sem abrir o navegador: `python servir.py 8001 --sem-navegador`.

> Abrir o `index.html` direto pelo arquivo não funciona: o navegador só carrega o wasm e libera
> a câmera quando a página vem de um servidor (localhost serve).

## Como funciona

| Arquivo | O que faz |
| --- | --- |
| `src/lib.rs` | App Rune: o palco, o HUD (status, medidor de movimento, botão da câmera) e as funções `bolha_*` que o JavaScript chama |
| `src/gfx.rs` | `Compositor` do Rune: no slot `effect(BUBBLE)` desenha a bolha com um pipeline WGSL próprio e envia o quadro da câmera para uma textura |
| `src/bolha.wgsl` | O shader: campo de distância 2D (esfera + modos de vibração + lóbulos com união suave) levantado em domo, refletindo um estúdio e a câmera, com Fresnel e película iridescente |
| `src/post.rs`, `src/post.wgsl` | Filtros: a bolha vai para uma textura fora da tela, passa pela cadeia de bloom e é composta com os demais filtros |
| `src/sim.rs` | O corpo em molas: acha os picos de movimento, liga cada pico a um lóbulo, inclina o centro e faz os modos vibrarem com movimentos repentinos |
| `src/input.rs` | Ponte entre a página e o app (grade de movimento e quadro da câmera) |
| `web/camera.js` | `getUserMedia`, diferença entre quadros numa grade de 16×12 células, envio do quadro 256×192 para o reflexo, fallback com mouse/toque, ponteiro e acelerômetro |
| `web/shape.js` | Formas: desenha a forma, texto ou imagem num canvas, tira o campo de distância (Felzenszwalb) e "infla" o interior (Poisson) para o domo cromado |
| `web/audio.js` | Fontes de som e análise (graves, médios, agudos com nível automático) |
| `web/beat-worklet.js` | Batidas no relógio do áudio: ataques do bumbo, BPM por autocorrelação e grade de tempo ("No tempo") ou cada ataque ("Em cada pancada") |
| `web/ui.js` | Botões, painel de configurações (envia a lista para `input::Config`) e o fundo salvo no IndexedDB |

Ajustes rápidos:

- **Sensibilidade**: `GAIN` e `NOISE` em `web/camera.js`.
- **Tamanho da bolha**: `BASE_RADIUS` em `src/sim.rs`.
- **Molas (mais mole/mais firme)**: os pares `k, c` nas chamadas `step(...)` em `Sim::step`.
- **Atração do mouse**: `POINTER_G` (força) e `POINTER_SOFT` em `src/sim.rs`.
- **Inclinação**: `TILT_G` (força), `TILT_DEAD` (zona morta) e `TILT_TAU` (suavização) em
  `src/sim.rs`; `DRAG` controla o quanto ela desliza.

O acelerômetro só funciona em contexto seguro (HTTPS ou `localhost`). Para testar no celular pela
rede local, sirva por HTTPS (por exemplo, com um túnel). No iOS, toque na tela uma vez para liberar
o sensor.
- **Cor do cromo e do estúdio**: `f0` e `studio()` em `src/bolha.wgsl`.

## Recompilar

Pré-requisitos: [rustup](https://rustup.rs), Python 3.11+ e o wasm-bindgen na mesma versão do lockfile:

```
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
```

O `rust-toolchain.toml` fixa o Rust 1.99.1, o mesmo do Rune. Depois:

```
cargo build --release --lib --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir dist --out-name app --remove-name-section target/wasm32-unknown-unknown/release/bolha.wasm
copy web\index.html dist\
copy web\camera.js dist\
copy web\ui.js dist\
copy web\audio.js dist\
copy web\beat-worklet.js dist\
copy web\shape.js dist\
```

As fontes `Inter-*.ttf` que estão em `dist/` vêm de `crates/rune/assets/web/` no repositório do
Rune. Elas só precisam ser copiadas de novo se você atualizar o Rune.

O script oficial (`scripts/web-build.sh` no repositório do Rune, roda no Git Bash) faz tudo isso
de uma vez, inclusive copiar as fontes. Use-o com `--no-html` para não sobrescrever o
`index.html`.

Para ver no desktop (janela nativa, sem câmera, só a animação automática):

```
cargo run --bin bolha
```

Ou gere uma imagem sem abrir janela: `cargo run --bin bolha -- --snap bolha.png --at 4`.
