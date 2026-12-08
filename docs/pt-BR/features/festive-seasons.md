# Épocas festivas

[English](../../en/features/festive-seasons.md)

> **Ainda não lançado.** As épocas festivas ficam escondidas e desligadas em todos os builds até que `FESTIVE_RELEASED` em [`festive-season.js`](../../../src/lib/services/festive-season.js) (e `RELEASED` na cópia da nova guia) passe a `true`. Para testá-las antes disso, defina `localStorage.spark_festive_preview` como `"true"` na interface do navegador; a página da nova guia também aceita `?season=`.

No Natal, no Ano Novo, no Halloween e na Páscoa, o Spark se enfeita sozinho: as cores de destaque mudam, a nova guia ganha um fundo festivo e uma decoração animada, e um pequeno ícone da época aparece em alguns lugares. Vem **ligado por padrão** e pode ser desligado em **Configurações → Aparência e disposição → Épocas festivas**.

## Datas

Todas as datas são a data local do computador. As janelas nunca se sobrepõem.

| Época | De | Até | Cores | Fundo da nova guia | Decoração | Ícone |
|---|---|---|---|---|---|---|
| Natal | 1º dez | 26 dez | vermelho e verde | *Nevasca* em azul-noite, verde-pinheiro e vermelho | neve caindo | bola de Natal |
| Ano Novo | 27 dez | 2 jan | dourado e champanhe | *Galaxy* em dourado e azul-marinho | fogos e confete | faísca |
| Halloween | 24 out | 31 out | laranja e roxo | *Nebula* em laranja e roxo | morcegos e abóboras | abóbora |
| Páscoa | Domingo de Ramos | Segunda-feira de Páscoa | lilás e menta | *Pôr do sol* em tons pastel | pétalas e ovos | ovo |

A Páscoa muda todo ano. O Spark a calcula com o cômputo gregoriano, e a página de Configurações mostra as datas deste ano ao lado de cada época. A troca acontece à meia-noite, e também quando a janela volta a ficar visível depois de o computador dormir.

## O que muda

- **Cores do app:** o destaque do navegador inteiro (aba selecionada, botões e chaves ativos, realces e anéis de foco), em todas as janelas e nos painéis que abrem em camadas separadas, com uma versão mais clara para o tema escuro e uma mais forte para o tema claro. Enquanto uma época está ativa, ela toma o lugar da [paleta de cores](color-palettes.md) e das cores do espaço de trabalho; a sua escolha não é alterada e volta quando a época termina ou o modo é desligado.
- **Fundo da nova guia:** uma versão da época de um dos fundos animados embutidos. Sem um fundo próprio, ele aparece direto. Se você escolheu um (imagem ou vídeo, o papel de parede da área de trabalho, Wallpaper Engine, fundo personalizado ou fundo por horário), o seu continua e um card na parte de baixo da nova guia pergunta: **Usar fundo festivo** ou **Manter o meu**. A resposta vale para aquela época daquele ano, em todas as novas guias, e pode ser mudada nas Configurações; fechar o card no X pergunta de novo na próxima nova guia. O seu fundo volta sozinho quando a época termina.
- **Decoração da nova guia:** uma animação leve desenhada sobre o fundo e embaixo do relógio, da barra de pesquisa e dos widgets. Ela nunca recebe cliques.
- **Ícones:** um ícone da época ao lado do relógio da nova guia, na faixa de abas horizontal ao lado do botão de nova aba e ao lado do título *Aparência e disposição* nas Configurações.

Cores com significado continuam como estão: o roxo das janelas privadas e das abas efêmeras, os estados de download e de backup, e os erros.

## Chaves

- **Temas festivos:** desliga tudo. A linha embaixo dela diz qual época está ativa agora, se houver.
- **Uma chave por época**, para pular só aquela época.
- **Decoração na nova guia:** desliga só a animação.
- **Fundo festivo na nova guia:** desliga o fundo festivo, e com ele a pergunta.
- **Usar o fundo de … no lugar do meu:** aparece só durante uma época, quando você tem um fundo próprio. É a resposta à pergunta da nova guia, e a muda quando você quiser; todas as novas guias abertas acompanham.

## Desempenho e acessibilidade

A decoração não roda, e não custa nada, quando:

- qualquer nível de Desempenho está ligado (painel Recursos);
- o sistema pede movimento reduzido;
- a nova guia está escondida.

Ela desenha no máximo 30 quadros por segundo, com um número de formas proporcional à janela. Uma falha nela é gravada no [log de erros](error-log.md) e só a decoração para.

## Como funciona

- As regras ficam em [`festive-season.js`](../../../src/lib/services/festive-season.js); a página da nova guia tem a própria cópia em [`public/new-tab/festive-season.js`](../../../public/new-tab/festive-season.js), e um teste confere que as duas concordam em todos os dias de 2024 a 2032.
- Cada janela calcula a época pela data e a marca na página como `data-season`; as cores são blocos em [`theme.css`](../../../src/styles/theme.css) e [`palette.css`](../../../public/new-tab/palette.css). Os painéis copiam o atributo do navegador.
- A pergunta é o [`festive-prompt.js`](../../../public/new-tab/festive-prompt.js); as respostas são salvas como `spark_festive_background_answers`, uma por época e ano (as últimas 8 são guardadas).
- A decoração é o [`festive-decor.js`](../../../public/new-tab/festive-decor.js), um canvas 2D.
- O fundo festivo é respondido primeiro pela agenda de fundos ([`background-schedule.js`](../../../public/new-tab/background-schedule.js)), o mesmo caminho que o fundo por horário usa.
- Para testar, a página da nova guia aceita `?season=christmas`, `newyear`, `halloween` ou `easter` no endereço.
- As chaves são salvas neste dispositivo como `spark_festive_seasons` e não fazem parte de backups nem da sincronização. Nada muda no lado nativo, então Windows e Linux se comportam igual.
