# Fundo da nova guia vindo da área de trabalho e do Wallpaper Engine

[English](../../en/features/system-wallpaper.md)

Em **Personalizar nova guia → Plano de fundo → Mídia de fundo**, com **Mostrar mídia de fundo** ligado, **Origem do fundo** escolhe de onde vem a imagem ou o vídeo atrás da nova guia:

| Origem | O que mostra |
|---|---|
| **Arquivo** | Uma imagem ou um vídeo escolhido do computador, como antes. Só esta origem tem **Escolher imagem ou vídeo…** e **Remover mídia**. |
| **Seguir papel de parede do sistema** | O que a área de trabalho mostra, atualizado sozinho quando ela muda. |
| **Wallpaper Engine** | Um papel de parede instalado no Wallpaper Engine, escolhido numa grade com pesquisa. No painel centralizado, numa janela com pelo menos 1040 px de largura, a pesquisa e a grade abrem numa coluna que desliza de baixo do painel e volta para baixo dele quando outra origem ou outro grupo é escolhido (`wallpaper-engine-side.js`; sem movimento com movimento reduzido ou no modo Desempenho); no painel do canto ou numa janela mais estreita elas ficam dentro dele. |

O escurecimento vale para todas as origens. O enquadramento (zoom e posição) fica separado: um arquivo tem o seu, e a área de trabalho e o Wallpaper Engine compartilham outro, que começa preenchendo a página inteira, como a área de trabalho. Um fundo da hora do dia e um fundo personalizado (**Personalizado**) continuam tendo prioridade, como já tinham sobre um arquivo.

## Seguir papel de parede do sistema

O Spark confere a área de trabalho a cada 3 segundos enquanto uma nova guia que a segue está visível; novas guias ocultas são atualizadas quando voltam a aparecer. Ele olha o monitor que mostra a janela do Spark:

1. **Wallpaper Engine**, quando está em execução (Windows): o papel de parede escolhido para esse monitor no `config.json` dele. Monitores sem escolha própria usam a do primeiro.
2. Senão, **o papel de parede do sistema**:
   - **Windows:** o papel de parede desse monitor (`IDesktopWallpaper`), ou o da área de trabalho. Imagens da apresentação de slides e do Windows Destaque são lidas do arquivo que o Windows guarda para elas, e cada imagem nova aparece.
   - **Linux:** GNOME, Budgie e Pantheon (`org.gnome.desktop.background`, com a imagem do estilo escuro quando ele está ativo), Cinnamon, MATE, KDE Plasma (a maior imagem de um pacote de papel de parede) e Xfce. Outros ambientes mostram uma mensagem dizendo que o papel de parede deles ainda não pode ser lido.

A linha de status abaixo da origem diz o que está sendo mostrado, por exemplo *Mostrando do Wallpaper Engine: Day*.

## Wallpaper Engine

O Spark lê os arquivos que o Wallpaper Engine deixa no disco; ele nunca conversa com o Wallpaper Engine nem altera nada. Ele encontra a Steam (no Windows pelo registro, no Linux em `~/.steam/steam`, `~/.local/share/Steam` e na pasta do Flatpak), todas as bibliotecas da Steam listadas em `libraryfolders.vdf` e os papéis de parede da Oficina (`steamapps/workshop/content/431960`) e das pastas `projects/myprojects` e `projects/defaultprojects` do Wallpaper Engine.

| Tipo de papel de parede | Na nova guia |
|---|---|
| Vídeo | O próprio vídeo, em repetição e sem som, a menos que a [Música de fundo](audio-background.md#música-de-fundo) esteja no som dele. MP4, M4V, WebM, OGV, MOV e MKV tocam quando têm o que o motor web decodifica (H.264, VP8/VP9, AV1). AVI, WMV e outros formatos mostram a prévia com uma mensagem. |
| Web | A própria página do papel de parede roda atrás da nova guia, num frame (veja abaixo). Ela recebe as configurações padrão do `project.json`, é pausada quando a nova guia some ou o Modo desempenho está ligado, e recebe os níveis do Equalizador de áudio quando ele está ligado. |
| Cena | Desenhada pelo reprodutor de cenas do próprio Spark (veja [Cenas](#cenas)): as imagens dela, com os efeitos, sprites animados e o paralaxe do mouse, as partículas, os textos e os modelos 3D, as luzes, a câmera e o bloom. O que o reprodutor ainda não desenha fica de fora, e uma cena que ele não consegue desenhar mostra a prévia, animada quando a pasta tem uma (`preview.gif`, `.webp`, `.mp4` ou `.webm`, escolhida antes de uma imagem parada). A grade marca como **Prévia** só as cenas cujo arquivo de cena não é encontrado. |
| Aplicativo | Não suportado: um programa não roda dentro de uma página. Fica desativado na grade; quando seguido pela área de trabalho, a prévia aparece com uma mensagem. |

O Wallpaper Engine não roda nativamente no Linux, então segui-lo vale para o Windows. Escolher um papel de parede instalado na grade também funciona no Linux quando uma biblioteca da Steam (por exemplo, pelo Proton) os tem.

## Cenas

O Wallpaper Engine desenha cenas com o motor próprio dele. O Spark as reproduz com um reprodutor de cenas próprio, escrito para WebGL 2 (`src-tauri/src/window/new_tab/system_wallpaper/scene_player/`), que roda como a página do papel de parede no mesmo frame de um papel de parede web. Cenas antigas cujo `project.json` não tem tipo mas indica um arquivo de cena `.json` também são cenas.

Uma cena indica os arquivos por caminhos como `materials/sky.tex` ou `shaders/effects/waterwaves.frag`. Como o Wallpaper Engine, o Spark procura cada um na pasta da cena, depois no pacote `scene.pkg` dela, depois na pasta `assets` do próprio Wallpaper Engine (os efeitos e shaders dele). O índice do pacote é lido uma vez e guardado enquanto o arquivo não muda.

Texturas (`.tex`) são decodificadas em Rust antes de chegar à página: RGBA simples, as de um e dois canais, DXT1, DXT3 e DXT5, as comprimidas com LZ4 e as que carregam um arquivo JPEG, PNG, GIF ou MP4, que chegam à página como esse arquivo. Folhas de sprites mantêm os quadros, e texturas de um e dois canais mantêm o formato, para que os shaders as leiam como os do Wallpaper Engine (uma textura de um canal é uma imagem branca com esse canal como opacidade).

| Desenhado | Ainda não desenhado |
|---|---|
| Imagens (camadas de imagem) com posição, tamanho, rotação, escala, pai, opacidade, cor e visibilidade, incluindo ajustes ligados a uma propriedade de usuário do projeto | Partículas de corda (desenhadas como sprites ou rastros), refração e iluminação de partículas, e shaders de partícula que não sejam o genérico do Wallpaper Engine |
| Os efeitos delas, com os shaders do próprio Wallpaper Engine reescritos em GLSL ES 3.00: vários de uma vez, com vários passes, máscaras, alvos de renderização próprios e os comandos de cópia e troca | Scripts de texto que importam módulos ou movem a camada (o texto fica como foi salvo) |
| Folhas de sprites animadas e texturas de vídeo | Reflexos (`_rt_Reflection`), sombras, HDR e iluminação em imagens e partículas |
| Camadas de tela cheia e de composição, que desenham sobre o que está abaixo delas, e modos de mesclagem de camada (multiplicar, tela, adição...) com as funções de mesclagem do próprio Wallpaper Engine | Animações de marionete (a imagem é desenhada parada) |
| Paralaxe do mouse e efeitos que seguem o ponteiro, a hora do dia e os níveis do Equalizador de áudio | Scripts e animações de linha do tempo das camadas, tremor e fade da câmera, sons |
| Partículas (veja abaixo) | |
| Cenas 3D e modelos 3D (veja abaixo), com as luzes e o bloom da cena | |
| Camadas de texto com a fonte (uma fonte do sistema ou o arquivo de fonte da própria cena), tamanho, alinhamento, fundo, efeitos e modo de mesclagem, e texto escrito por um script, como um relógio ou uma data | |

**Partículas** (`particles/*.json`: faíscas, fogo, brasas, chuva, neve, poeira, névoa...) são simuladas pelo reprodutor (`particles.js`) e desenhadas como um quadrado com textura cada, com a textura, a mesclagem (aditiva ou translúcida) e o overbright do material. Ele conhece os emissores de esfera e de caixa (taxa, rajadas, duração, direções, velocidade), os inicializadores de tempo de vida, tamanho, cor, opacidade, velocidade, velocidade turbulenta, rotação e giro, e os operadores de movimento (gravidade, arrasto), giro, desaparecimento, mudanças de tamanho, cor e opacidade, oscilação de opacidade, tamanho e posição, turbulência, vórtice e atração por ponto de controle, incluindo pontos de controle que seguem o ponteiro. Renderizadores de sprite desenham cada partícula girada pela rotação dela, renderizadores de rastro a esticam ao longo do caminho, e texturas em folha de sprites tocam os quadros ao longo da vida de cada partícula ou mostram um aleatório. Sistemas filhos também são desenhados: os fixos no próprio lugar, e os que seguem, nascem com ou morrem com as partículas do pai. Um objeto da cena pode mudar a quantidade, a taxa, o tempo de vida, o tamanho, a velocidade, a opacidade e a cor do seu sistema, e um sistema começa tão adiantado na vida quanto o arquivo dele diz, então já abre em andamento. Cada cena abre com as mesmas partículas, e nenhum sistema guarda mais de 6000.

**Cenas 3D** (as que não têm projeção plana) são vistas por uma câmera com perspectiva: a `camera` da cena (olho, centro, cima) e o campo de visão, perto e longe dela, que segue os caminhos de câmera da cena (`scripts/camera_*.json`) um depois do outro, suavizada entre as chaves, com o zoom deles. Uma cena 3D toma o formato da janela, então a câmera vê mais ou menos dos lados. **Modelos** (`.mdl`, versões 0004 a 0026) são lidos pelo reprodutor (`models.js`): cada malha indica o material e guarda os vértices (posição, normal, tangente e um ou dois conjuntos de coordenadas de textura) e triângulos, e é desenhada com o shader, o teste de profundidade e o descarte de faces do material. Modelos sólidos são desenhados na ordem da cena, e os transparentes depois deles, do mais longe ao mais perto. Uma cena plana também desenha os modelos dela, de frente, ou com perspectiva quando o objeto pede. Os modelos são iluminados por até quatro luzes da cena (pontuais, spot e direcionais), com as cores de ambiente e de céu, pela função de iluminação que o Wallpaper Engine escreve para os shaders dele, que o reprodutor escreve a partir das funções de luz do próprio Wallpaper Engine. Partículas numa cena 3D ficam de frente para a câmera. O **bloom**, quando a cena o liga, é desenhado como o Wallpaper Engine o desenha sem HDR: as partes claras da cena, acima do limiar dela, num quarto do tamanho, desfocadas e somadas de volta com a força e a tonalidade dela.

**Camadas de texto** são desenhadas numa imagem com o desenho de texto do navegador (`text.js`), que depois passa pelas mesmas etapas de uma camada de imagem: efeitos, modo de mesclagem, cor, opacidade e lugar. A fonte é uma fonte do sistema (`systemfont_arial` é a Arial) ou o arquivo de fonte da própria cena. O tamanho em pontos do Wallpaper Engine é maior que o de um navegador, então um ponto são 3,4 pixels da cena. A caixa cresce quando o texto não cabe mais, para o lado oposto ao do alinhamento do texto, e a âncora do objeto diz qual ponto da caixa fica na origem dele. Um texto escrito por um script (um relógio, uma data) roda esse script, com os ajustes próprios e os do usuário, algumas vezes por segundo, e a imagem só é desenhada de novo quando o texto muda. Um script que não pode rodar aqui (um que importa os módulos do Wallpaper Engine, ou que falha) deixa o texto como a cena o salvou, e isso vai para o log de erros.

A nova guia diz ao reprodutor onde está o ponteiro (o próprio frame deixa o ponteiro passar para a página) e o pausa como um papel de parede web. A prévia da cena aparece enquanto ela carrega (uma cena grande leva alguns segundos) e dá lugar à cena no primeiro quadro. O reprodutor desenha no máximo 30 quadros por segundo e não maior do que o necessário para cobrir a janela. Quando algo não pode ser desenhado (uma camada ou um efeito cujo shader não compila, uma textura que falta, reflexos), a cena toca sem isso e a nova guia escreve um aviso no log de erros com o que ficou de fora. Quando nada pode ser desenhado (sem WebGL 2, nenhuma camada que funcione, o contexto gráfico perdido), a prévia da cena aparece no lugar e o motivo vai para o log de erros como aviso.

## Privacidade e segurança

A página nunca indica um arquivo. O Spark encontra os arquivos e os guarda numa tabela própria; a página recebe endereços do protocolo `spark-wallpaper` (`http://spark-wallpaper.localhost/<token>/<número>` no Windows, `spark-wallpaper://localhost/…` no Linux). O token muda a cada vez que o Spark abre, e o Spark só responde a uma guia que mostra a página de nova guia: um site que descubra um endereço recebe um erro. Para um arquivo só, o protocolo entrega apenas imagens e vídeos, em trechos de no máximo 4 MiB por vez. Para um papel de parede web ou uma cena, a tabela guarda a pasta dele (a que tem o `project.json`), e o resto do endereço indica um arquivo dentro dela (para uma cena, também um arquivo do pacote dela, da pasta `assets` do Wallpaper Engine ou do reprodutor de cenas, em `__spark_scene/`): nomes que saem da pasta, por `..`, separadores codificados ou links, recebem erro. As páginas dele recebem, primeiro no `<head>`, um pequeno script que dá a elas o que o Wallpaper Engine daria (`wallpaperPropertyListener` com as configurações padrão, `wallpaperRegisterAudioListener` com 128 níveis, pausa). A página roda num frame com `sandbox="allow-scripts allow-same-origin"`: a origem dela é a do protocolo, não a da nova guia, então ela não alcança a página da nova guia, a ponte dela nem o Spark, não abre janelas, não envia formulários nem navega a guia, e o ponteiro passa por ela até os controles da página. A política de segurança de conteúdo permite o protocolo só como origem de imagens, mídia e frames.

Falhas ao ler a área de trabalho vão para o log de erros uma vez, não a cada 3 segundos, dizendo o que não pôde ser lido.
