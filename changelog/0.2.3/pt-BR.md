# Spark 0.2.3

## Melhorias

- O **widget do Discord** não mantém mais um cliente inteiro do Discord (algumas centenas de megabytes) carregado o tempo todo: a página escondida do Discord é carregada só enquanto um card está na tela (a barra lateral de guias verticais ou uma nova aba visível) e é fechada depois de 2 minutos fora de vista. Quando um card volta, ele se preenche de novo em alguns segundos. Um painel do Discord que você abriu continua conectado, como antes.
- Os **popovers de zoom, histórico, mídia, privacidade e permissões do site**, o **cartão de erro**, a lista do **preenchimento automático** e a **prévia ao arrastar aba** agora devolvem a memória depois de ficarem fechados por um minuto (dois no preenchimento automático), em vez de guardá-la até o Spark fechar. A próxima abertura os cria de novo.
- O **seletor de workspaces** e o **menu de favoritos** não são mais carregados na abertura para todos: carregam na primeira vez que você os abre e são liberados depois de um minuto fechados.
- Um **plano de fundo personalizado (animado) da nova aba** libera a memória de vídeo assim que você troca de plano de fundo, e o canvas escondido que desenha as imagens dos presets é liberado 10 segundos depois da última imagem.
- A grade do **Wallpaper Engine** nas configurações da nova aba não mantém mais as imagens (muitas vezes animadas) carregadas depois que você escolhe outra fonte ou fecha o painel.

## Correções

- Corrigido o desligamento do **widget do Discord**, que deixava a página escondida do Discord carregada, ocupando algumas centenas de megabytes de memória, até o Spark ser reiniciado. Agora ela é fechada na hora.
- Corrigido o Spark às vezes **travar** com uma nova aba aberta e o **widget do Spotify** ligado: a checagem em segundo plano do widget esperava pela janela enquanto segurava o que a página da nova aba precisava para responder.
- Corrigido o Spark abrir de novo sozinho depois de ser encerrado pelo **Gerenciador de Tarefas** no Windows: ele confundia o motor web encerrado com uma queda e reiniciava. Agora ele fecha; uma queda de verdade do motor continua reiniciando o app.
