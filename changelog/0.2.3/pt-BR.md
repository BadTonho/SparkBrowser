# Spark 0.2.3

## Melhorias

- O **widget do Discord** não mantém mais um cliente inteiro do Discord (algumas centenas de megabytes) carregado o tempo todo: a página escondida do Discord é carregada só enquanto um card está na tela (a barra lateral de guias verticais ou uma nova aba visível) e é fechada depois de 2 minutos fora de vista. Quando um card volta, ele se preenche de novo em alguns segundos. Um painel do Discord que você abriu continua conectado, como antes.

## Correções

- Corrigido o desligamento do **widget do Discord**, que deixava a página escondida do Discord carregada, ocupando algumas centenas de megabytes de memória, até o Spark ser reiniciado. Agora ela é fechada na hora.
