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
| Cena | A prévia, animada quando a pasta tem uma (`preview.gif`, `.webp`, `.mp4` ou `.webm`, escolhida antes de uma imagem parada): cenas são desenhadas pelo motor próprio do Wallpaper Engine, que o Spark não consegue rodar. A grade as marca como **Prévia**. |
| Aplicativo | Não suportado: um programa não roda dentro de uma página. Fica desativado na grade; quando seguido pela área de trabalho, a prévia aparece com uma mensagem. |

O Wallpaper Engine não roda nativamente no Linux, então segui-lo vale para o Windows. Escolher um papel de parede instalado na grade também funciona no Linux quando uma biblioteca da Steam (por exemplo, pelo Proton) os tem.

## Privacidade e segurança

A página nunca indica um arquivo. O Spark encontra os arquivos e os guarda numa tabela própria; a página recebe endereços do protocolo `spark-wallpaper` (`http://spark-wallpaper.localhost/<token>/<número>` no Windows, `spark-wallpaper://localhost/…` no Linux). O token muda a cada vez que o Spark abre, e o Spark só responde a uma guia que mostra a página de nova guia: um site que descubra um endereço recebe um erro. Para um arquivo só, o protocolo entrega apenas imagens e vídeos, em trechos de no máximo 4 MiB por vez. Para um papel de parede web, a tabela guarda a pasta dele (a que tem o `project.json`), e o resto do endereço indica um arquivo dentro dela: nomes que saem da pasta, por `..`, separadores codificados ou links, recebem erro. As páginas dele recebem, primeiro no `<head>`, um pequeno script que dá a elas o que o Wallpaper Engine daria (`wallpaperPropertyListener` com as configurações padrão, `wallpaperRegisterAudioListener` com 128 níveis, pausa). A página roda num frame com `sandbox="allow-scripts allow-same-origin"`: a origem dela é a do protocolo, não a da nova guia, então ela não alcança a página da nova guia, a ponte dela nem o Spark, não abre janelas, não envia formulários nem navega a guia, e o ponteiro passa por ela até os controles da página. A política de segurança de conteúdo permite o protocolo só como origem de imagens, mídia e frames.

Falhas ao ler a área de trabalho vão para o log de erros uma vez, não a cada 3 segundos, dizendo o que não pôde ser lido.
