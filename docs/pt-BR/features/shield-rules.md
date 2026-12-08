# Regras do escudo

[English](../../en/features/shield-rules.md)

As regras próprias do escudo podem ser corrigidas sem uma nova versão do Spark. Quando o YouTube muda o nome de um campo ou de um botão de anúncio, ou surge uma nova rede de anúncios, a correção é publicada como dados e chega ao Spark em poucas horas.

## O que as regras contêm

| Regras | Usadas por |
|--------|------------|
| Hosts bloqueados (redes de anúncio e rastreamento) | As verificações do próprio Spark em navegações e downloads, e o filtro de requisições dentro das páginas |
| Elementos escondidos em todos os sites | A folha de estilo do escudo |
| YouTube: campos removidos dos dados do player, caixas de anúncio escondidas | [Remoção de anúncios do YouTube](../testing/ad-blocking.md#remoção-de-anúncios-do-youtube) |
| YouTube: botões de pular, classes de anúncio do player, marcadores de anúncio | [Pular anúncios automaticamente](auto-skip-ads.md) |

As listas de filtros (EasyList, EasyPrivacy e NoCoin) são separadas e já se atualizam sozinhas todos os dias.

As regras são **dados, não código**. Os scripts que as usam estão embutidos no Spark, então uma regra só pode mudar o que é escondido ou bloqueado, nunca executar algo numa página.

## De onde vêm

As regras são publicadas pelo repositório [spark-filters](https://github.com/TonhoStudios/spark-filters) e assinadas com a chave dele, que não é a chave que assina o [FFmpeg](ffmpeg.md). O Spark só usa um arquivo publicado quando:

- a assinatura bate com a chave embutida no Spark;
- todas as regras passam pelas verificações do Spark: nomes de host com pelo menos um ponto, seletores que não conseguem fechar a própria regra CSS nem abrir outra, nomes simples para campos e classes;
- o serial é maior que o das regras em uso, então regras antigas nunca voltam;
- este Spark é pelo menos a versão que as regras pedem (`min_spark`).

Quando uma verificação falha, o arquivo inteiro é recusado e as regras atuais continuam.

## Quando valem

- O Spark começa com as regras embutidas nele, ou com regras mais novas baixadas numa execução anterior.
- Dois minutos depois de abrir e depois a cada 6 horas, o Spark procura regras mais novas (a cada 30 minutos depois de uma falha).
- As regras novas valem na hora para as verificações do próprio Spark. As páginas abertas depois recebem as novas regras de página. As páginas já abertas mantêm as regras com que começaram até serem recarregadas.
- As regras baixadas ficam em `filter-lists/shield-rules.json` na pasta de dados do Spark.

Cada seletor é uma regra CSS própria, então um seletor que o motor da página não entende só derruba a si mesmo. Os seletores de pular e de marcador são testados na página antes, e um que o motor recusa fica de fora.

## Erros

As falhas vão para o [log de erros](error-log.md) com o tipo `shield-rules`: um download que falhou, um arquivo recusado e o motivo, ou regras que precisam de um Spark mais novo.

Mantenedores: como mudar e publicar as regras está em [Regras do escudo (mantenedores)](../contributing/shield-rules.md).
