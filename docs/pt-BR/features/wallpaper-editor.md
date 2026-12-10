# Editor de plano de fundo personalizado

[English](../../en/features/wallpaper-editor.md)

**Personalizar a nova guia → Plano de fundo → Personalizado → Personalizar** abre o editor em uma guia própria (`spark://wallpaper`). É uma página própria do navegador: ela não consegue chamar nenhum comando do navegador, e tudo o que desenha e lê fica na página.

## Layout

- **Barra da esquerda:** duas abas. **Opções** lista os looks: **Nebula**, **Space**, **Galaxy**, **Mar**, **Pôr do sol**, **Buraco negro**, **Nevasca**, **Chuva** e **Gotas** (os nomes seguem o idioma da interface). **Presets** é onde você guarda suas configurações: **Salvar preset** guarda, com um nome, uma cópia de tudo o que você ajustou, clicar em um preset mostra ele de novo e ✕ exclui.
- **Barra da direita:** as configurações do look escolhido.
- **Centro:** o plano de fundo ao vivo, desenhado com WebGL e atualizado a cada ajuste.

## Os looks

Cada look tem suas próprias configurações de **Forma** e **Movimento**, e a barra da direita muda quando você escolhe outro look. Os valores de cada look são guardados separadamente: ao voltar a um look, os controles estão como você deixou. Cada visual também tem as próprias **Cores** e o próprio **Mapa de gradiente**: começa com uma paleta que combina com ele (Nebula e Space começam com a mesma paleta quente) e mantém as suas alterações enquanto você experimenta os outros. Correção e Efeitos (abaixo) são compartilhados por todos.

- **Nebula:** nuvens que se movem, com um campo de estrelas que cintilam. Forma: Escala, Ondulação, Contraste, Estrelas. Movimento: Velocidade, Direção (para frente ou para trás) e Ângulo (o rumo em que as nuvens se movem).
- **Space:** estrelas em profundidade, vindo na sua direção a velocidades diferentes sobre um brilho suave. Forma: Densidade, Tamanho, Cintilação, Profundidade (quanto as camadas diferem em velocidade), Brilho de fundo. Movimento: Velocidade, Direção (na sua direção ou para longe) e Balanço (o campo todo se move de um lado para o outro).
- **Galaxy:** braços espirais divididos em filamentos e aglomerados de estrelas, cortados por faixas de poeira, girando em torno de um núcleo luminoso. Forma: Braços, Torção, Núcleo, Poeira, Estrelas, Inclinação (quanto o disco é visto de lado). Movimento: Velocidade de rotação, Direção (horário ou anti-horário) e Respiração (a espiral aperta e afrouxa devagar).
- **Mar:** água vista de cima, com uma rede de luz em movimento e espuma nas cristas. Forma: Escala, Ondulação, Reflexos de luz, Espuma. Movimento: Velocidade, Direção (para frente ou para trás) e Ângulo (para onde vai a correnteza).
- **Pôr do sol:** o sol no horizonte de um mar visto em perspectiva, com nuvens e o reflexo cintilante. Forma: Tamanho do sol, Altura do sol, Ondas, Reflexo, Nuvens, Horizonte. Movimento: Velocidade e Direção (na sua direção ou para longe).
- **Buraco negro:** uma sombra escura com um anel de luz, um disco de gás quente girando em volta, o lado de trás do disco curvado por cima e por baixo e estrelas distorcidas. Forma: Tamanho, Disco, Inclinação, Lente gravitacional, Brilho, Estrelas. Movimento: Velocidade de rotação e Direção.
- **Nevasca:** camadas de neve em distâncias diferentes dentro de uma névoa em movimento. Forma: Densidade, Tamanho dos flocos, Névoa. Movimento: Velocidade, Vento (o sinal define o lado) e Rajadas.
- **Chuva:** gotas batendo em um chão molhado visto em perspectiva, com respingos, anéis e luzes refletidas. Forma: Densidade, Tamanho dos anéis, Respingos, Chuva caindo, Reflexos. Movimento: Velocidade e Vento.
- **Gotas:** uma poça vista de cima, em que cada gota espalha anéis que se cruzam. Forma: Densidade, Tamanho dos anéis, Anéis por gota, Reflexo. Movimento: Velocidade e Deriva do reflexo.

Nevasca, Chuva e Gotas não têm Direção: inverter o tempo faria a neve e as gotas subirem.

## Cores, gradiente e efeitos

- **Cores:** oito amostras (clique em uma para escolher a cor), **Aleatório**, **De uma imagem** (lê uma imagem do seu disco e guarda as oito cores principais; a imagem não é enviada para lugar nenhum) e **Cores ativas**, quantas das oito o gradiente usa.
- **Mapa de gradiente:** **Mistura** (sRGB, Linear, OKLab ou OKLCH), **Paradas** (arraste uma alça, ou foque nela e use as setas, com Shift para passos maiores), **Viés** e **Nitidez**. **Redefinir** restaura esta seção para os valores iniciais do visual exibido.
- **Correção:** Brilho, Contraste e Saturação.
- **Efeitos:** **Granulação** (Clássica ou Filme, quantidade, tamanho, cor, foco nos tons médios, semente e animação), **Tom** (Nenhum ou ACES, exposição em EV), **Vinheta** e **Arte com dither** (dither ordenado). **Redefinir** restaura esta seção.

## Usar um preset como plano de fundo da nova guia

Um preset lembra com qual look foi feito. Cada preset que você salva aparece como um cartão em **Personalizar a nova guia → Plano de fundo → Personalizado**, com uma imagem parada dele: um quadro do seu look com as suas configurações, alguns segundos dentro do movimento. Um único canvas WebGL escondido desenha todas as imagens (`__sparkNebula.preview`), e cada uma é desenhada uma vez e copiada depois. Esse canvas e o seu contexto WebGL são devolvidos 10 segundos depois da última imagem e criados de novo quando outra imagem é necessária; se o WebGL não estiver disponível, o cartão mostra as cores do preset. Clique em um cartão para usá-lo como plano de fundo da página de nova guia (ele é desenhado ao vivo, atrás do relógio e dos widgets); clique de novo no cartão escolhido para voltar ao plano de fundo de imagem ou vídeo. Sair do plano de fundo personalizado libera na hora o seu contexto WebGL (e a memória de vídeo dele), em vez de só quando a página é fechada. Enquanto há um plano de fundo personalizado escolhido, ele substitui o de imagem ou vídeo. As páginas de nova guia abertas se atualizam sozinhas quando você escolhe um preset ou quando salva um novo no editor. Uma cópia das configurações fica guardada junto com a sua escolha, então excluir o preset no editor não muda o plano de fundo.

## Limites por enquanto

Os presets e o plano de fundo escolhido ficam neste dispositivo, no armazenamento das próprias páginas, e não entram nos backups. O que você está editando não é salvo sozinho; a barra de cima (salvar, exportar, predefinições) e os outros looks vêm depois. O desenho pausa enquanto a guia está escondida e é limitado a uma densidade de pixels de 1,5 para ficar leve. Se a janela do navegador não tiver WebGL, a página avisa em vez de desenhar.
