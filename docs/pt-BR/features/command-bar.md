# Aparência da Barra de Comandos

[English](../../en/features/command-bar.md)

A Barra de Comandos (**Ctrl + K** por padrão) abre sobre a página. A camada transparente mantém o desfoque configurado sem escurecer nem clarear a página. O mesmo vale para a barra de endereços centralizada e o pop-up de configurações. O que ela busca e executa está descrito em [Notas e sessões na Barra de Comandos](./command-search.md).

## Ações e configurações

Abra **Todas as ações** para explorar guias e janelas, navegação e mídia, workspaces ou ferramentas. **Configurações** reúne as categorias e os itens pesquisáveis das configurações do navegador, incluindo os atalhos personalizados. Use as setas para selecionar uma linha e Enter para executar. Esc volta um nível e recupera a busca anterior. Na tela inicial, fecha a barra.

- Digite `sombras` para consultar o valor atual e escolher uma opção ou digite `desativar sombras` e pressione Enter. Experimente `tema claro`, `desfoque 15` ou `abas verticais`. A barra mostra o valor confirmado e continua aberta para a próxima alteração.
- Os campos numéricos aceitam números inteiros no intervalo indicado. O zoom da página, por exemplo `zoom 125%`, exige uma página HTTP ou HTTPS ativa no aplicativo instalado. A disponibilidade depende da plataforma e da janela.
- Uma configuração com seta abre a seção correspondente em pop-up ou guia, conforme sua preferência. Gerencie senhas, backups e exclusão de histórico nessa tela. Fechar uma guia ou sair pela lista de comandos exige confirmação.
- A busca é local. A barra reconhece nomes e sinônimos em inglês e português. Só aplica o valor após um clique ou Enter.

## Como ela é

Os [controles de aparência das janelas](./window-appearance.md) definem o fundo da barra. Escolha 100% de opacidade para ocultar totalmente o texto da página. Para ter um painel translúcido e manter a página nítida ao redor, diminua a opacidade, aumente o **Desfoque das janelas** e deixe o **Desfoque atrás de diálogos** em zero.

- Usa a mesma superfície, borda e sombra dos outros painéis do navegador, então acompanha o tema (escuro ou claro), o estilo do fundo da janela (Fosco, Vidro, Gelo) e a paleta de cores.
- É limpa: uma linha de entrada, uma lista com um leve tom na linha selecionada (sem contorno, brilho nem deslocamento), selos pequenos e neutros e um rodapé de uma linha com as teclas.
- O campo de texto comporta o texto de ajuda ("Buscar, ir a um endereço ou executar um comando").

## Como funciona

- Dentro do aplicativo a barra é desenhada por uma camada nativa acima da página. A barra de verdade fica na janela do navegador, fora da tela, e guarda toda a lógica; a camada mostra uma cópia dela e repassa o que você digita, as setas, o **Enter** e os cliques.
- **Esc**, **Ctrl + K**, um clique fora da barra ou a troca para outra janela a fecham. Ao fechar, o teclado volta para a janela do navegador.
- A camada é preparada alguns segundos depois de o navegador iniciar e mantida por três minutos após cada uso, então abri-la pelo atalho é rápido.
- Fora do aplicativo (a interface vista num navegador comum) não há camada nativa, então a barra é desenhada na página como antes.
