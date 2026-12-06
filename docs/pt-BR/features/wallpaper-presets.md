# Presets de plano de fundo

[English](../../en/features/wallpaper-presets.md)

**Personalizar nova guia → Plano de fundo → Presets** salva com um nome tudo o que a página Plano de fundo define.
Você pode voltar a um preset depois, ou levá-lo para outro computador em um arquivo `.sparkwallpaper`.

Não confunda com os presets do [editor de plano de fundo](wallpaper-editor.md), que guardam as configurações de um
visual animado. Um preset de plano de fundo pode incluir um deles, mas guarda também o resto da página.

## O que um preset guarda

| Parte | O que contém |
|---|---|
| **Mídia de fundo** | Se o fundo aparece, de onde ele vem (um arquivo, a área de trabalho, o Wallpaper Engine e o papel de parede escolhido), o escurecimento, o enquadramento (posição e zoom, para um arquivo e para a área de trabalho ou o Wallpaper Engine) e o arquivo de imagem ou vídeo |
| **Fundo personalizado** | O fundo animado escolhido em **Personalizado**, com suas configurações, ou nenhum |
| **Fundo por horário** | A agenda definida em *Relógio*: se está ligada, o início e o fundo de cada período, as imagens e vídeos dos períodos e os presets do editor de plano de fundo que os períodos usam |
| **Equalizador de áudio** | Ligado ou desligado, cor, intensidade, opacidade e estilo |
| **Música de fundo** | Origem, reprodução, volume, o link e o arquivo de música |

Ao salvar, todas as partes são guardadas, junto com uma cópia de cada arquivo. Salvar um preset com um nome que já
existe pede **Substituir**, que o sobrescreve.

A guia da música não é guardada, porque ela só existe enquanto o Spark está aberto. Um preset que toca de uma guia
guarda o link, e o Spark o abre de novo quando a guia não existe mais.

## Usando a lista

Cada preset salvo mostra o nome, a data em que foi salvo e as suas partes.

- **Aplicar** traz todas as partes de volta na hora, sem recarregar. As outras novas guias abertas também mudam. O
  equalizador e a música são salvos pelo Spark como qualquer mudança feita na página.
  - Uma janela privada não tem equalizador nem música, então lá o preset é aplicado sem eles.
  - Uma parte cujo arquivo sumiu ainda é aplicada; um período do horário sem o seu arquivo mantém o seu próprio fundo.
  - Se o preset usa um papel de parede do Wallpaper Engine que não está instalado, escolha outro.
- **Renomear** muda o nome; os nomes continuam únicos.
- **Excluir** pede confirmação e então remove o preset e as cópias dos arquivos.

Podem existir até 50 presets.

## Exportar e importar

**Exportar** abre uma caixa embaixo do preset onde você escolhe o que vai no arquivo:

- uma caixa para cada parte que o preset tem, todas marcadas no início;
- **Incluir os arquivos de mídia**, que mostra quanto eles acrescentam. Fica desligada quando as partes escolhidas não
  têm arquivos.

**Exportar arquivo** manda o arquivo para os seus downloads, com o nome do preset (`Noite.sparkwallpaper`). Ele passa
pelos downloads do Spark como qualquer outro download, então aparece na lista de downloads. Quando o Spark está
configurado para perguntar onde salvar, ele pergunta.

**Importar** lê um arquivo `.sparkwallpaper` e adiciona o preset dele à lista, com " (2)" no nome quando o nome já
está em uso. O preset não é aplicado sozinho: **Aplicar agora** aparece ao lado da mensagem. Só as partes que estão no
arquivo são aplicadas, e o resto da página fica como está.

Os presets do editor de plano de fundo usados pela agenda por horário são adicionados ao editor quando o preset é
aplicado:
- um que já existe é reaproveitado;
- um cujo id já é de outro preset diferente ganha um id novo, e a agenda é atualizada para usá-lo;
- se o editor já tem 100 presets, nenhum é adicionado e o log de erros registra isso.

## O arquivo

Um arquivo `.sparkwallpaper` é um único contêiner binário, então vídeos grandes nunca são convertidos em texto:

1. os 8 bytes `SPARKWP1`;
2. o tamanho do manifesto, como um número de 32 bits sem sinal, little endian;
3. o manifesto, JSON em UTF-8:
   `{format: "spark-wallpaper-preset", version: 1, name, exported, parts, media: [{slot, mediaType, mime, name?, offset, size}]}`;
4. os bytes de cada arquivo, um depois do outro. Cada `offset` é contado a partir do primeiro byte depois do
   manifesto.

A importação confere o arquivo antes de guardar qualquer coisa, e o recusa quando:
- o começo não é `SPARKWP1`;
- a versão é mais nova do que este Spark conhece;
- o manifesto passa de 1 MB ou não é um JSON válido;
- um arquivo fica fora do contêiner, passa de 1 GB, ou tem um tipo que não combina com o seu lugar.

O lugar define o tipo aceito: imagens (JPEG, PNG, GIF, WebP, AVIF, BMP) ou vídeos (MP4, WebM, Ogg) para os fundos, e
áudio para a música.

Partes desconhecidas são descartadas, e cada valor é trazido de volta para a faixa que a página aceita. As
configurações de áudio são conferidas de novo pelo Spark quando são salvas. Um arquivo recusado não adiciona nada,
avisa na página e grava o motivo no [log de erros](error-log.md).

## Como funciona

- A lista fica no `localStorage` (`spark_wallpaper_config_presets`). Os arquivos ficam em espaços de mídia próprios,
  `preset:<id>:<slot>`, por meio de `window.__sparkWallpaperMedia` (`public/new-tab/wallpaper.js`). O método `store`
  dele guarda um arquivo como está, sem reduzir as imagens de novo.
- Aplicar um preset:
  1. copia os arquivos para os espaços em uso;
  2. grava as mesmas chaves que os controles da própria página gravam;
  3. avisa os scripts da página com eventos `storage`, que eles já seguem para mudanças feitas em outra nova guia;
  4. envia as configurações de áudio por `spark-audio-setting`.

  `window.__sparkAudioSettings()` (`widgets.js`) as lê quando um preset é salvo.
- Os scripts:
  - `public/new-tab/wallpaper-presets-file.js`: as partes, as verificações e o formato do arquivo;
  - `wallpaper-presets-store.js`: salvar, aplicar, renomear, excluir, exportar, importar;
  - `wallpaper-presets.js`: o painel.
- O download do arquivo exportado:
  - **Windows:** um endereço `blob:` não tem nome de arquivo próprio (a última parte é um id aleatório), então o Spark
    usa o nome que a página sugere (`transfer::engine_name`). Ele ainda passa pelas verificações de sempre.
  - **Linux:** o WebKitGTK já entrega ao Spark o nome sugerido. Baixar a partir da nova guia lá ainda não foi testado.
- Testes: `tests/new-tab-wallpaper-presets-file.test.mjs`, `tests/new-tab-wallpaper-presets.test.mjs` e os testes dos
  espaços de mídia em `tests/new-tab-wallpaper.test.mjs`.
