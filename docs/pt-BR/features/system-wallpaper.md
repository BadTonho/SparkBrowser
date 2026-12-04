# Fundo da nova guia vindo da área de trabalho e do Wallpaper Engine

[English](../../en/features/system-wallpaper.md)

Em **Personalizar nova guia → Plano de fundo → Mídia de fundo**, com **Mostrar mídia de fundo** ligado, **Origem do fundo** escolhe de onde vem a imagem ou o vídeo atrás da nova guia:

| Origem | O que mostra |
|---|---|
| **Arquivo** | Uma imagem ou um vídeo escolhido do computador, como antes. Só esta origem tem **Escolher imagem ou vídeo…** e **Remover mídia**. |
| **Seguir papel de parede do sistema** | O que a área de trabalho mostra, atualizado sozinho quando ela muda. |
| **Wallpaper Engine** | Um papel de parede instalado no Wallpaper Engine, escolhido numa grade com pesquisa. |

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
| Vídeo | O próprio vídeo, sem som e em repetição. |
| Cena | A imagem de prévia (muitas vezes um GIF animado, em baixa resolução): cenas são desenhadas pelo motor próprio do Wallpaper Engine, que o Spark não consegue rodar. A grade as marca como **Prévia**. |
| Web, aplicativo | Ainda não suportados. Ficam desativados na grade; quando seguidos pela área de trabalho, a prévia aparece com uma mensagem. |

O Wallpaper Engine não roda nativamente no Linux, então segui-lo vale para o Windows. Escolher um papel de parede instalado na grade também funciona no Linux quando uma biblioteca da Steam (por exemplo, pelo Proton) os tem.

## Privacidade e segurança

A página nunca indica um arquivo. O Spark encontra os arquivos e os guarda numa tabela própria; a página recebe endereços do protocolo `spark-wallpaper` (`http://spark-wallpaper.localhost/<token>/<número>` no Windows, `spark-wallpaper://localhost/…` no Linux). O token muda a cada vez que o Spark abre, e o Spark só responde a uma guia que mostra a página de nova guia: um site que descubra um endereço recebe um erro. O protocolo só entrega imagens e vídeos, em trechos de no máximo 4 MiB por vez, e a política de segurança de conteúdo o permite apenas como origem de imagens e mídia.

Falhas ao ler a área de trabalho vão para o log de erros uma vez, não a cada 3 segundos, dizendo o que não pôde ser lido.
