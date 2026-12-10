# Spark 0.2.3

## Melhorias

- O **widget do Discord** não mantém mais um cliente inteiro do Discord (algumas centenas de megabytes) carregado o tempo todo: a página escondida do Discord é carregada só enquanto um card está na tela (a barra lateral de guias verticais ou uma nova aba visível) e é fechada depois de 2 minutos fora de vista. Quando um card volta, ele se preenche de novo em alguns segundos. Um painel do Discord que você abriu continua conectado, como antes.
- Os **popovers de zoom, histórico, mídia, privacidade e permissões do site**, o **cartão de erro**, a lista do **preenchimento automático** e a **prévia ao arrastar aba** agora devolvem a memória depois de ficarem fechados por um minuto (dois no preenchimento automático), em vez de guardá-la até o Spark fechar. A próxima abertura os cria de novo.
- O **seletor de workspaces** e o **menu de favoritos** não são mais carregados na abertura para todos: carregam na primeira vez que você os abre e são liberados depois de um minuto fechados.
- Um **plano de fundo personalizado (animado) da nova aba** libera a memória de vídeo assim que você troca de plano de fundo, e o canvas escondido que desenha as imagens dos presets é liberado 10 segundos depois da última imagem.
- A grade do **Wallpaper Engine** nas configurações da nova aba não mantém mais as imagens (muitas vezes animadas) carregadas depois que você escolhe outra fonte ou fecha o painel.
- **Abertura mais rápida e menor uso de memória no bloqueador de anúncios:** o motor de filtros compilado agora fica em cache em disco e é recarregado diretamente quando as listas não mudaram. No Linux, as regras de conteúdo do WebKit são reaproveitadas do armazenamento em vez de recompiladas a cada abertura, e o texto bruto das listas não fica mais retido permanentemente na memória.
- **Menor uso de CPU ociosa e interface mais fluida:** painéis e popovers nativos agora acompanham sua âncora por observadores de redimensionamento, rolagem e layout em vez de consultar a cada quadro de animação; a lista de abas pré-computa consultas de divisão, grupo e seleção e respeita Movimento Reduzido e o modo Desempenho; a barra de comandos, os popovers de privacidade/mídia/zoom e os diálogos de QR Code e encerramento agora carregam sob demanda; e a checagem em segundo plano do pulo automático no YouTube pausa quando desativada.
- **Histórico e filtragem de requisições mais rápidos:** adicionado índice no banco para consultas de histórico por endereço, cache de comandos SQLite frequentes, espaçamento da limpeza de histórico expirado, migração de consultas somente-leitura para o pool de leitura, redução de alocações e re-parse de URLs no filtro de requisições do Windows, limite nos contadores de bloqueio por site e redução para 32 MB do limite de leitura de executáveis para prévia de ícone de download.

## Correções

- Corrigido um possível deadlock por inversão de ordem de travas ao mover abas entre workspaces e movida a gravação da conta do Google Drive para fora da thread de interface do WebView, para o worker do banco de dados.
- Corrigidos erros na interface e no backend nativo que podiam ser descartados ou gravados apenas no console em vez de chegar ao registro de erros.

- Corrigido o desligamento do **widget do Discord**, que deixava a página escondida do Discord carregada, ocupando algumas centenas de megabytes de memória, até o Spark ser reiniciado. Agora ela é fechada na hora.
- Corrigido o Spark às vezes **travar** com uma nova aba aberta e o **widget do Spotify** ligado: a checagem em segundo plano do widget esperava pela janela enquanto segurava o que a página da nova aba precisava para responder.
- Corrigido o Spark abrir de novo sozinho depois de ser encerrado pelo **Gerenciador de Tarefas** no Windows: ele confundia o motor web encerrado com uma queda e reiniciava. Agora ele fecha; uma queda de verdade do motor continua reiniciando o app.
