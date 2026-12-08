# Ferramentas FFmpeg

[English](../../en/contributing/ffmpeg-tools.md)

Como é publicada a versão do FFmpeg que o Spark baixa sob demanda ([FFmpeg sob demanda](../features/ffmpeg.md)), e como o Spark a encontra.

## Onde fica

A versão é publicada por um repositório separado, o [TonhoStudios/spark-tools](https://github.com/TonhoStudios/spark-tools), para que uma nova build do FFmpeg chegue aos usuários sem uma nova versão do Spark. Esse repositório tem o script de compilação (`ffmpeg/build.sh`), o workflow (`.github/workflows/ffmpeg.yml`), os scripts de assinatura e o manifesto assinado (`manifests/ffmpeg.json`). O README dele explica o formato do manifesto.

Ele também está ligado a este repositório como submodule do git em [`tools/spark-tools`](../../../tools/spark-tools), para os dois poderem ser editados no mesmo workspace:

- Clone com `git clone --recurse-submodules`, ou rode `git submodule update --init` num clone existente.
- Mudanças dentro de `tools/spark-tools` recebem commit e push **no spark-tools**. Depois o Spark registra o novo commit do submodule num commit próprio.
- O workflow faz o commit de cada manifesto novo direto no spark-tools. Rode `git submodule update --remote tools/spark-tools` para trazê-lo.
- O Spark compila sem o submodule: o CI e os pacotes não o baixam, e o manifesto embutido no Spark é uma cópia (veja abaixo).

## Publicar uma build

1. No spark-tools, rode **Actions → FFmpeg** com a versão do FFmpeg (uma release listada em [ffmpeg.org](https://ffmpeg.org/download.html), por exemplo `9.1`) e um número de build novo. Pela linha de comando: `gh workflow run ffmpeg.yml -R TonhoStudios/spark-tools -f version=9.1 -f build=2`.
2. O workflow compila `linux-x86_64` (no Ubuntu 22.04, para rodar onde o AppImage roda) e `windows-x86_64` (compilação cruzada com MinGW-w64). O script confere o código-fonte do FFmpeg com a chave de assinatura das releases do FFmpeg e o zlib com o SHA-256 dele antes de compilar.
3. Ele publica a release `ffmpeg-<versão>-<build>` com os arquivos `.gz` que o Spark baixa, o `SHA256SUMS`, o código-fonte do FFmpeg e o `COPYING.LGPLv2.1`.
4. Ele escreve o `manifests/ffmpeg.json`: para cada sistema, o endereço do download, o tamanho e o SHA-256 dele e o SHA-256 do programa que está dentro, com um serial uma unidade maior que o do manifesto anterior. Ele o assina com a chave Ed25519 do secret `TOOLS_SIGNING_KEY`, confere se cada download bate e faz o commit na `main`.

As instalações do Spark que têm o FFmpeg encontram a nova build em uma ou duas execuções (veja abaixo). Nada no Spark precisa mudar.

## Como o Spark usa o manifesto

O código fica em [`src-tauri/src/tools/ffmpeg/manifest.rs`](../../../src-tauri/src/tools/ffmpeg/manifest.rs):

- `PUBLIC_KEYS` guarda a metade pública da chave de assinatura. Um manifesto só é usado se a assinatura dele bater com uma delas, se os endereços começarem pelo endereço das releases do spark-tools, se os hashes forem SHA-256 e se os tamanhos forem razoáveis.
- O `manifest.json`, ao lado do código, é uma cópia do `manifests/ffmpeg.json` embutida no Spark. Ela é usada quando o repositório não pode ser acessado, e o serial dela é o menor que o Spark aceita.
- Antes de instalar, o Spark baixa o manifesto da `main`. Um mais novo é salvo como `tools/ffmpeg-manifest.json` na pasta de dados. Um manifesto com serial menor que um já visto é recusado, então um manifesto antigo não pode ser reaproveitado. Remover o FFmpeg mantém esse arquivo.
- Cada build instalada guarda, na pasta dela (`tools/ffmpeg-<versão>-<build>`), o manifesto de onde veio. O Spark usa o mais novo que estiver assinado e confere o programa com o hash dele.
- Uma vez por execução, 90 segundos depois de abrir, o Spark procura uma build mais nova se o FFmpeg dele estiver instalado, a instala em segundo plano e remove as builds antigas.

Ao preparar uma versão do Spark, copie o `manifests/ffmpeg.json` atual para `src-tauri/src/tools/ffmpeg/manifest.json`, para que as instalações novas comecem da build mais recente. O teste Rust `the_bundled_manifest_is_signed_and_has_every_system` e o `tests/ffmpeg-tools.test.mjs` conferem a cópia. Com o submodule baixado, o `tests/ffmpeg-tools.test.mjs` também falha enquanto a cópia for mais antiga que o `tools/spark-tools/manifests/ffmpeg.json`, para lembrar de copiá-lo.

## A chave de assinatura

- A chave privada é o secret `TOOLS_SIGNING_KEY` do environment `signing` do spark-tools, que só workflows rodando a partir da `main` conseguem ler. O workflow a confere com a chave pública antes de compilar. O mantenedor guarda uma cópia offline (fora de qualquer repositório). Sem ela, nenhum manifesto novo pode ser publicado.
- A chave pública fica no spark-tools (`keys/signing-key.pub.pem`) e em `PUBLIC_KEYS`.
- Para trocar a chave, adicione a nova chave pública em `PUBLIC_KEYS` e lance uma versão do Spark primeiro. Só depois troque o secret e a chave pública no spark-tools. Tire a chave antiga do Spark em uma versão seguinte.

## O que a build contém

Só o que o Spark executa: os protocolos `file` e `pipe`; os leitores de MOV/MP4, Matroska, MPEG-TS, AAC e MP3; o gravador de MP4 e o gravador `image2pipe`; os decodificadores de vídeo H.264, HEVC, VP8, VP9 e MPEG-4; os decodificadores de áudio AAC, MP3, AC-3 e Opus (só para ler a taxa de amostragem de uma faixa de áudio pura); o codificador PNG; o redimensionamento; e os filtros de cópia de fluxo. Não há rede, acesso a dispositivos nem código GPL ou não livre. Para suportar mais formatos, habilite-os no `ffmpeg/build.sh` do spark-tools e publique uma nova build.
