# Spark 0.2.1

## Novas funcionalidades

- Em *Personalizar nova guia → Organizar tela → Mover itens*, todo item tem um **X** que o remove da nova guia; **Cancelar** traz de volta o que foi removido.
- A barra de pesquisa da nova guia pode ser escondida: **Mostrar barra de pesquisa** em *Personalizar nova guia → Atalhos*, ou o X dela em *Organizar tela*.

- **Presets de plano de fundo:** *Personalizar nova guia → Plano de fundo → Presets* salva com um nome tudo o que a página Plano de fundo define: a mídia de fundo e seu arquivo, o fundo personalizado, o fundo por horário, o equalizador de áudio e a música de fundo. Os presets salvos aparecem como cards com uma imagem do seu fundo e da página por cima dele (o relógio, a barra de pesquisa e os widgets) e um botão **Aplicar**; clicar em um deles o abre em uma janela flutuante que cresce a partir do card, onde ele pode ser aplicado, exportado e excluído, e renomeado clicando no nome ou na caneta ao lado dele. **Exportar** gera um arquivo `.sparkwallpaper` em que você escolhe quais partes vão e se os arquivos de mídia vão junto, e **Importar** adiciona um arquivo desses à lista.

## Melhorias

- **Cenas do Wallpaper Engine agora rodam na nova guia** em vez de mostrar só a prévia: o Spark as desenha com um reprodutor de cenas próprio, com as imagens, os efeitos (ondas de água, chroma key, tonalidade, desfoque, tremor, balanço e muitos outros, com os shaders do próprio Wallpaper Engine), sprites animados, texturas de vídeo e paralaxe do mouse, seguindo os níveis do Equalizador de áudio. Partículas, texto, modelos 3D e animações de marionete ainda não são desenhados: a cena roda sem eles, e uma cena que não pode ser desenhada (como uma 3D) continua mostrando a prévia. Cenas antigas salvas sem tipo agora também são reconhecidas como cenas.
- Os presets de plano de fundo em *Personalizar nova guia → Plano de fundo → Personalizado* agora mostram uma imagem de como cada um fica, em vez de só as cores.
- Em *Personalizar nova guia → Plano de fundo → Mídia de fundo*, os papéis de parede do Wallpaper Engine agora abrem numa coluna própria que desliza de baixo do painel centralizado, e volta para baixo dele quando outra origem é escolhida, com mais espaço para a grade, em vez de uma pequena área com rolagem dentro dele. Nos estilos de janela Vidro, Liquid glass e Gelo, a coluna tem o mesmo vidro translúcido do painel.
- Em *Personalizar nova guia → Relógio*, a prévia ao vivo agora fica numa janela flutuante à direita do painel centralizado quando a janela tem espaço para ela; ela desliza de baixo do painel quando você abre a página Relógio e volta para baixo dele quando você sai, e as opções ganham o painel inteiro.
- No estilo de janela Liquid glass, os botões dentro de *Personalizar nova guia* (os grupos de Plano de fundo e de Música e vídeo, os botões de ação, as guias abertas para tocar, as opções da música de fundo e, em *Mídia de fundo*, a escolha da origem, a linha de status, o botão de ajuda e a busca e os papéis de parede do Wallpaper Engine) agora têm uma superfície sólida própria, então continuam legíveis sobre qualquer papel de parede. As notas e as descrições embaixo dos interruptores em *Personalizar nova guia* (como as do Discord) também aparecem com força total lá. A barra de pesquisa da nova guia mantém lá o vidro, com o texto, o texto de exemplo e o botão de pesquisa mais fortes, para ser lida sobre um papel de parede claro.
- Em *Personalizar nova guia → Plano de fundo*, a **Música de fundo** agora tem um grupo próprio na lista à esquerda, em vez de ficar abaixo do equalizador de áudio.
- O histórico, os favoritos, as sugestões do endereço e da nova aba, as notas e os feeds não esperam mais uma gravação longa terminar, como um backup ou a limpeza do histórico: eles são lidos ao mesmo tempo.
- O cartão de prévia da guia e o painel de download de vídeos não tentam mais de novo, na hora, uma imagem que acabou de falhar: passar o mouse de novo sobre uma guia ocupada não espera mais por ela, e imagens de pôster quebradas não são mais baixadas cada vez que o painel abre.
- As conexões do próprio Spark (atualizações, sincronização, extensões, listas de filtros, feeds e widgets) agora confiam nos certificados instalados no sistema operacional, como as páginas, então também funcionam em redes cujos certificados foram adicionados por uma organização.
- No Windows, quando a interface do navegador trava por um segundo ou mais, o log de erros agora mostra o código que estava rodando, o que permite descobrir a causa dos travamentos.

## Correções

- Corrigido, no Windows, o nome dos arquivos que uma página cria e oferece para download (como uma exportação feita no próprio navegador): eles eram salvos com um id aleatório e sem extensão, e agora mantêm o nome que a página dá.
- Corrigido o equalizador de áudio, e as outras configurações de *Personalizar nova guia*, que não podiam mais ser alteradas depois de configurar a música de fundo: a página ficava salvando as mesmas configurações sem parar e deixava os controles desativados.
- Corrigidas as opções da **Música de fundo** em *Personalizar nova guia → Plano de fundo*: cada bolinha agora fica logo ao lado do seu texto, em vez de solta no meio da linha, e o campo do link tem uma caixa visível.
- Corrigido o Spark fechando sem deixar rastro quando aberto com um argumento `--profile`, `--erase-profile` ou de janela privada inválido: agora ele grava o motivo no log de erros e fecha.
- Corrigidos os avisos de travamento no log de erros que não diziam nada sobre o que o app fazia quando a interface parava de responder logo depois de abrir: agora eles listam as etapas da inicialização e o carregamento da interface, e dizem quando ela travou antes do primeiro comando.
