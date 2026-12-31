# Spark 0.2.5-beta.3

## Melhorias

- O Spark verifica a memória com menos frequência entre janelas e atualiza apenas os ícones de sites que mudaram.
- Ao salvar a sessão, o Spark pula os registros das janelas que não mudaram. A navegação em listas longas do histórico ficou mais rápida.

## Correções

- As janelas maximizadas reabrem nos monitores salvos mesmo quando você as moveu enquanto estavam maximizadas.
- No Windows, **Abrir local do arquivo** seleciona o arquivo baixado no Explorador de Arquivos.
- A limpeza de downloads respeita o período escolhido e mantém as transferências que podem ser retomadas.
- A sincronização automática de backups aguarda a verificação inicial e preserva edições feitas durante o envio. Se um backup local falhar, o Spark aguarda 15 minutos antes de tentar novamente.
- A restauração de notas atualiza os editores abertos. Ao sair, o Spark aguarda o salvamento das notas de todas as janelas.
- Digitar na barra de endereços desfaz imediatamente a seleção anterior.
- Se um serviço opcional falhar na inicialização, os demais serviços ainda podem carregar.
