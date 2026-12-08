# FFmpeg sob demanda

[English](../../en/features/ffmpeg.md)

O Spark pode baixar uma versão pequena do [FFmpeg](https://ffmpeg.org/) na primeira vez que algo precisar dele. Nada é baixado antes disso, e o instalador não o inclui.

## Para que é usado

- **Vídeos com o som em uma faixa separada.** Alguns streams HLS, como os do Reddit, entregam a imagem e o som em duas playlists. O [Baixar vídeo](video-download.md) salva as duas faixas e o FFmpeg as junta em um `.mp4` sem recodificar, por isso é rápido e não perde qualidade.
- **Prévias de vídeo em Downloads.** O primeiro quadro de arquivos MP4, MOV, WebM e MKV no [painel de downloads](downloads-popover.md).

## Como é baixado

- **A partir de um vídeo.** Uma qualidade com o som separado mostra um aviso com o tamanho do download, e o botão dela diz **Baixar FFmpeg e o vídeo**. Ao pressioná-lo, o FFmpeg é baixado, com o progresso no próprio botão, e depois o vídeo.
- **Pelas Configurações.** **Configurações → Downloads → FFmpeg** mostra se ele está instalado, com **Baixar** e **Remover**.

O arquivo vem de uma release do repositório [spark-tools](https://github.com/TonhoStudios/spark-tools) (`ffmpeg-<versão>-<build>`). Qual arquivo baixar, com o SHA-256 dele e o SHA-256 do programa que está dentro, fica em um manifesto assinado com a chave desse repositório. O Spark só usa um manifesto cuja assinatura bate com a chave embutida nele. Antes de o download ser descompactado, o SHA-256 dele é comparado com o manifesto, e o do programa também, depois de descompactado. Um arquivo que não confere é descartado. O programa fica na pasta `tools/ffmpeg-<versão>-<build>` da pasta de dados do Spark, compartilhada por todos os perfis. O Spark o confere de novo na primeira vez que o usa em cada execução, e não usa um programa que foi alterado no disco.

## Atualizações

Uma nova build do FFmpeg pode ser publicada sem uma nova versão do Spark. Uma vez por execução, 90 segundos depois de abrir, o Spark confere o manifesto assinado se o FFmpeg dele estiver instalado. Quando há uma build mais nova, ela é baixada e conferida em segundo plano, e a antiga é removida. O Spark nunca volta para um manifesto mais antigo que um que já viu. Quando o repositório não pode ser acessado, o Spark usa o manifesto embutido nele.

Quando a cópia do próprio Spark não está instalada, um `ffmpeg` encontrado no `PATH` é usado no lugar. Isso é comum no Linux, onde as distribuições empacotam o FFmpeg. Como nas prévias, um programa dentro das pastas de download, da pasta temporária ou da pasta atual nunca é usado.

## A versão compilada

FFmpeg 9.1 (cerca de 2,5 MB de download), sob a licença LGPL 2.1 ou posterior, sem partes GPL ou não livres. Ela contém só o que o Spark precisa: leitura de MP4, MOV, Matroska/WebM, MPEG-TS, AAC e MP3, gravação de MP4, os decodificadores H.264, HEVC, VP8, VP9 e MPEG-4 e o codificador PNG para as prévias, e nenhum acesso à rede. No Windows é um único `ffmpeg.exe`. No Linux é um único programa `ffmpeg`, que só precisa da biblioteca C do sistema. Há versões para Windows e Linux em x86-64. Em outros sistemas, só um FFmpeg no `PATH` pode ser usado. A release também traz o código-fonte do FFmpeg de onde a versão foi compilada e a licença dele.

## Como ele roda

O FFmpeg roda como um programa separado, sem janela de console e com o ambiente vazio. Ele lê só arquivos locais (`-protocol_whitelist file`) e copia uma faixa de vídeo e uma de áudio (`-c copy`). Pausar ou cancelar o download o interrompe, e ele é interrompido de qualquer forma depois de 30 minutos. As mensagens dele vão para o log de erros quando a junção falha. As faixas temporárias são apagadas depois.

## Erros

Toda falha é gravada no [log de erros](error-log.md) em `ffmpeg`, com a etapa que falhou: download, hash, descompactação, colocar o programa no lugar ou juntar as faixas. Na interface, um download que falhou mostra *Não foi possível baixar o FFmpeg*, e uma junção que falhou mostra *Não foi possível juntar o vídeo e o som* no painel de downloads.

Mantenedores: como publicar uma nova versão está em [Ferramentas FFmpeg](../contributing/ffmpeg-tools.md).
