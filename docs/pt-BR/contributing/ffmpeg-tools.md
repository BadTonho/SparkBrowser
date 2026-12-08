# Ferramentas FFmpeg

[English](../../en/contributing/ffmpeg-tools.md)

Como publicar a versão do FFmpeg que o Spark baixa sob demanda ([FFmpeg sob demanda](../features/ffmpeg.md)) e como apontar o Spark para ela.

## Publicar uma versão

1. No GitHub, rode **Actions → FFmpeg tools** com a versão do FFmpeg (uma release listada em [ffmpeg.org](https://ffmpeg.org/download.html), por exemplo `9.1`) e um número de build (`1`, aumentado para publicar a mesma versão de novo).
2. O workflow roda o [`tools/ffmpeg/build.sh`](../../../tools/ffmpeg/build.sh) para `linux-x86_64` (no Ubuntu 22.04, para rodar onde o AppImage roda) e `windows-x86_64` (compilado de forma cruzada com o MinGW-w64). Antes de compilar, o script confere o código-fonte do FFmpeg com a chave de assinatura das releases do FFmpeg, e o zlib com o SHA-256 dele.
3. Ele publica a release `tools-ffmpeg-<versão>-<build>` com:
   - `ffmpeg-<versão>-linux-x86_64.gz` e `ffmpeg-<versão>-windows-x86_64.exe.gz`, os arquivos que o Spark baixa;
   - `SHA256SUMS`, com os hashes dos arquivos `.gz`, dos programas dentro deles e do código-fonte;
   - `SIZES`, os tamanhos dos arquivos `.gz`;
   - o código-fonte do FFmpeg (`ffmpeg-<versão>.tar.xz`) e o `COPYING.LGPLv2.1`, que a LGPL pede que sejam oferecidos junto com o programa.

A release nunca é marcada como **latest**, e a tag dela não começa com `v`. O atualizador só lê tags `v…`, e o workflow do Copr só roda para elas, então a release não é confundida com uma versão do Spark.

## Apontar o Spark para ela

Em [`src-tauri/src/tools/ffmpeg/release.rs`](../../../src-tauri/src/tools/ffmpeg/release.rs):

- `VERSION` e `BUILD` precisam ser iguais aos da tag da release, e cada `file` precisa ter a versão.
- Para cada sistema, copie do `SHA256SUMS` o hash do arquivo `.gz` para `compressed_sha256` e o hash do programa para `program_sha256`, e copie do `SIZES` o tamanho para `compressed_bytes`.

Enquanto um hash estiver vazio, o Spark não oferece download para aquele sistema; ele ainda pode usar um FFmpeg no `PATH`. O `tests/ffmpeg-tools.test.mjs` confere que a versão é a mesma no código e no workflow, que a versão compilada continua LGPL e que os comandos estão registrados.

Uma nova versão vai para uma pasta própria (`tools/ffmpeg-<versão>-<build>`). Quando um usuário a baixa, as versões mais antigas são removidas.

## O que a versão compilada contém

Só o que o Spark roda: os protocolos `file` e `pipe`; os leitores de MOV/MP4, Matroska, MPEG-TS, AAC e MP3; o gravador de MP4 e o gravador `image2pipe`; os decodificadores H.264, HEVC, VP8, VP9 e MPEG-4; o codificador PNG; redimensionamento; e os filtros de cópia de fluxo. Não há rede, acesso a dispositivos nem código GPL ou não livre. Para suportar mais formatos, ative-os no `build.sh`, publique uma nova versão e atualize o `release.rs`.
