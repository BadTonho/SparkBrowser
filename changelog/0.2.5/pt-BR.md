# Spark 0.2.5

## Melhorias

- Reduzimos as medições repetidas de memória e as tarefas em segundo plano entre janelas. O Spark agora atualiza apenas os ícones de sites que mudaram.
- Reduzimos as gravações de janelas sem alterações e otimizamos a paginação do histórico em perfis grandes.
- **Preenchimento de cartões mais seguro:** cartões de pagamento agora só são sugeridos, preenchidos e oferecidos para salvar em páginas criptografadas `https://` (ou endereços locais de desenvolvimento), protegendo os dados contra conexões sem criptografia.
- **Proteção reforçada do Windows Hello e do cofre:** desativar ou reconfigurar o Windows Hello no cofre agora exige confirmação quando a opção de pedir sempre está ativa, e adicionar o Windows Hello ao bloqueio do app valida a credencial atual antes de substituir a chave do sistema.
- **Backups criptografados compatíveis entre sistemas:** a criptografia de backups agora normaliza senhas em Unicode NFC para que senhas com acentos abram corretamente em diferentes sistemas operacionais, limpa chaves derivadas e contatos salvos da memória ao descartar e exige parâmetros mínimos mais fortes na derivação de chaves.
- **Inicialização mais rápida e SQLite mais enxuto:** o carregamento dos filtros de bloqueio agora roda em paralelo com a limpeza da sessão, os favicons usam índice no banco, o arquivo WAL do SQLite tem limite de tamanho e o script do player PiP é montado uma única vez em cache.
- **Sugestões da Nova Aba sempre dentro da tela:** quando a barra de pesquisa fica próxima à base da página inicial, a lista de sugestões abre para cima automaticamente com rolagem dentro da área visível.
- **Links abrem ao lado da guia atual:** abrir links em uma nova guia (clique do meio / Mouse 3, `Ctrl+clique`, `target="_blank"` ou menu de contexto) agora insere a nova guia logo à frente da guia de origem em ordem (`atual → link 1 → link 2`), reiniciando ao trocar de guia. Abrir uma nova guia em branco (`Ctrl+T` / `+`) continua indo para o final.
- **Vídeo flutuante (Picture-in-Picture) mais prático e opção de player nativo:** o vídeo flutuante agora abre no canto inferior direito da janela do navegador (e do monitor) onde o vídeo está tocando e pode ser arrastado por qualquer área do vídeo, não apenas pela barra superior. Em **Configurações → Aparência e disposição → Player de vídeo flutuante**, agora também é possível alternar opcionalmente do player padrão do Spark para o Picture-in-Picture nativo do motor para máxima nitidez.
- **Arrastar guias entre janelas:** arrastar uma guia para fora da janela e soltá-la sobre a barra de guias de outra janela do Spark (horizontal ou vertical, inclusive entre monitores com escalas de DPI diferentes) agora move a guia diretamente para essa janela e a traz para a frente, mantendo uma nova guia aberta na janela de origem caso fosse a última.
- **Atualizações de abas mais leves em múltiplas janelas:** os snapshots de abas para várias janelas abertas agora são montados em uma única passada sem duplicar o estado por janela, e os percentis de diagnóstico são pré-calculados uma vez por atualização.
- **Configurações → Novidades atualizado e verificado automaticamente:** a seção **Novidades** agora usa um registro declarativo de controles reais, inclui as funções novas da `0.2.4` e `0.2.5` (Player de vídeo flutuante, Barra de Comandos, Sombras das janelas e Perfil inicial) e conta com verificação automática nos testes para nunca ficar desatualizada em novas versões.

## Correções

- Corrigido o problema que fazia as janelas reabrirem no mesmo monitor depois de mover uma janela maximizada para outra tela e sair do Spark.
- A limpeza de downloads agora remove registros concluídos e o histórico na mesma operação, respeita o período escolhido e mantém transferências que podem ser retomadas.
- A sincronização automática aguarda a leitura inicial, preserva edições feitas durante o envio e para diante de conflitos. Backups locais com falha aguardam 15 minutos antes de tentar novamente.
- As notas restauradas são atualizadas nos editores abertos. Ao fechar, o Spark aguarda as notas de todas as janelas e isola tentativas de gravação que excedem o prazo.
- Digitar na barra de endereços limpa a seleção anterior imediatamente. Uma falha em um serviço opcional na abertura já não impede a inicialização dos demais.
- Corrigidas a queda intermitente de taxa de quadros e a perda de nitidez/resolução no vídeo flutuante (Picture-in-Picture), mantendo a aba de origem em prioridade normal de memória, evitando o estrangulamento de `visibility: hidden`, recapturando e ajustando a proporção quando a resolução do vídeo muda (`resize`) e atualizando a escala de DPI ao trocar de monitor.
- Corrigido o Auto skip ads ficando desativado e sem responder a cliques no YouTube quando o bloqueio de anúncios ou as proteções do site estavam desligados. Agora ele funciona de forma independente, permitindo os anúncios (evitando o aviso de bloqueador do YouTube) e ainda assim pulando-os.
- Corrigidos o encaixe de abas e o redimensionamento do divisor no Split View em janelas secundárias quando usam um layout diferente da janela principal, além de evitar animação de deslizamento durante transições de tela cheia.
- Corrigido o sumiço do fundo dos WebViews (incluindo os painéis do Split View) ao abrir o menu de opções (`...`) da barra superior em janelas pequenas, passando o menu para um popover nativo acima da página.
- Corrigida a barra de rolagem nos botões de workspace da barra superior em janelas pequenas: quando os botões inteiros não cabem, passam a exibir apenas os ícones; quando nem os ícones cabem, colapsam para um único ícone do workspace ativo que abre um menu dropdown nativo logo abaixo do botão.
- Corrigido o salvamento de downloads de releases do GitHub e outras URLs redirecionadas/assinadas (como links com UUID sem extensão) com um UUID aleatório no Windows em vez do nome real do arquivo enviado em `Content-Disposition` ou sugerido pelo motor.
- Corrigido o botão **Abrir local do arquivo** no painel de Downloads abrindo a pasta Documentos em vez de selecionar o arquivo baixado no Windows (removendo o prefixo `\\?\` e usando `SHOpenFolderAndSelectItems` / fallback `/select,"caminho"`).

- Corrigidas falhas e perda de isolamento em popups de login e janelas flutuantes Picture-in-Picture abertos a partir de workspaces isolados ou contêineres de conta.
- Corrigidos links dentro de popups de sites que não abriam nada em vez de abrir uma aba na janela principal, além de notificar quando um popup é bloqueado.
- Corrigidos conflitos de tela cheia no Windows e liberada a entrada em tela cheia para vídeos exibidos no painel secundário do Split View.
- Corrigidos riscos de travamento (deadlock) e encerramento prematuro de downloads durante o fechamento do navegador e a importação de backups, além de isolar callbacks nativos do Windows e GTK contra pânicos.
- Corrigido o retorno de downloads já apagados após reiniciar o navegador, removendo registros concluídos também da fila de downloads retomáveis e podando falhas antigas na inicialização.
- Corrigido um loop contínuo de CPU e IPC no painel de Histórico quando mais de 200 sites únicos eram carregados.
- Corrigidos um erro ao reverter o interruptor de modo escuro forçado em caso de falha, um vazamento de listeners ao alternar o layout da barra superior e o fechamento acidental de abas ao soltar o botão do meio do mouse.
- Corrigida a navegação Voltar/Avançar no Linux usando a API nativa do WebKitGTK em vez de script injetado, além de bloquear redirecionamentos para a rede local em feeds RSS e limites de memória no sync do Google Drive.
- Corrigidos descartes silenciosos de erros no download de atualizações e em pontes da interface para que toda falha fique registrada no log de erros.
