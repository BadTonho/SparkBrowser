# Painel de recursos

[English](../../en/features/resources.md)

O botão **Recursos** (um medidor) vem **desligado por padrão**. Ligue em **Configurações → Botões da barra** (a engrenagem na barra superior). Ele abre um painel sob o botão com os recursos do navegador e as ferramentas de limpeza.

## O que o painel mostra

- **Memória**: a soma do que as abas abertas usam, com quantas abas estão abertas e quantas estão hibernadas, e um **limite de memória**.
- **Processador**: a parte do processador inteiro que as páginas estão usando, e um **limite do processador**.
- **Internet**: a velocidade com que as páginas estão recebendo, e um **limite de velocidade**.
- **Limpeza**: abre a lista do que pode ser limpo.

Os números se atualizam a cada dois segundos enquanto o painel está aberto. Eles só são medidos nesse momento, porque medir a rede custa um pouco.

## Limites

Cada limite é uma barra que você arrasta até o valor desejado, com o valor escolhido centralizado acima dela. Você também pode **clicar no número e digitar um valor exato** (memória em GB, processador em % e internet em Mbps) e apertar Enter. Os valores digitados ficam dentro do que o limite permite: memória de 0,25 a 128 GB, processador de 1 a 95%, internet de 0,1 a 1000 Mbps. Arraste a barra até o fim, à direita, ou apague o número, para **Sem limite**. O limite é aplicado quando você solta a barra ou confirma o número e fica salvo neste dispositivo.

| Limite | Faixa | O que faz |
| --- | --- | --- |
| **Memória** | 512 MB a 16 GB, de 512 em 512 MB | A aba em que você está nunca é mexida. Quando as abas abertas usam mais que o limite, as outras são hibernadas, as que você usou há mais tempo primeiro, quantas forem necessárias para caber (verificado a cada poucos segundos e na hora, quando você muda o limite ou troca de aba). Abas com formulário sendo editado, mídia tocando, download ou picture-in-picture, e abas fixadas ou protegidas não são hibernadas; enquanto estão em segundo plano, elas são orientadas a usar o mínimo de memória que o motor consegue devolver (só no Windows) e voltam ao normal quando você as abre. Uma aba hibernada volta quando você a abre. Se só a aba em que você está já usa mais que o limite, não há mais o que fazer: o limite nunca fecha nem deixa lenta a aba que você está usando. |
| **Processador** | 10 a 90%, de 5 em 5 | A parte do processador inteiro que o motor web pode usar, com as páginas juntas. A interface do próprio navegador fica fora do limite, então continua responsiva; as páginas só ficam mais lentas quando o alcançam. |
| **Internet** | 1 a 1000 Mbps: de 1 em 1 até 10, de 5 em 5 até 50, de 10 em 10 até 100, depois de 100 em 100 | A velocidade da rede das páginas (download e envio) e dos downloads do próprio navegador. |

### Por sistema

- **Windows**: o limite do processador é um teto rígido (um job object sobre os processos do motor, inclusive os que ele inicia depois), e o limite de internet desacelera as páginas pelo protocolo de desenvolvedor do motor. A medida da rede também vem dele.
- **Linux**: o limite do processador só **abaixa a prioridade** dos processos web, então faz diferença quando o computador está ocupado, e é desfeito ao reiniciar o navegador (voltar a prioridade exige privilégios). O motor não tem controle sobre a rede das páginas, então o limite de internet vale só para os **downloads do próprio navegador**, e a rede não é medida. O Linux ainda não foi testado.
- Downloads iniciados por uma página (e não pela caixa de downloads do navegador) seguem o limite de internet no Windows só até onde a emulação de rede do motor os alcança.

## Modo desempenho e Modo jogo

No topo do painel: um controle deslizante **Modo desempenho** e um interruptor **Modo jogo**. Os dois vêm desligados e ficam salvos neste aparelho; uma mudança vale para todas as janelas e novas guias abertas. O nível em uso aparece à direita do controle.

| Nível | O que faz |
| --- | --- |
| **Desligado** | Nada muda. |
| **Desempenho** | As animações e transições da interface, dos painéis e da nova guia param (as coisas mudam na hora). O desfoque sai: as superfícies Vidro e Gelo mantêm a cor, mas não desfocam mais o que está atrás. O fundo da nova guia fica parado: um vídeo pausa no quadro que está mostrando, uma imagem animada (um GIF, como a prévia de uma cena do Wallpaper Engine) mostra um quadro, e um fundo **Personalizado** desenha um quadro. O efeito de som da nova guia (o fundo que reage ao áudio) para, e a captura de áudio por trás dele também. |
| **Ultra desempenho** | Tudo do **Desempenho** e mais: todas as superfícies ficam **sólidas** (o estilo escolhido nas Configurações é mantido e volta depois); a nova guia fica **sem fundo**, só com a cor da página; o limite do processador fica em no máximo **25%** e o de memória em no máximo **1 GB**, como com um jogo aberto; e as partes ao vivo atualizam menos: o relógio perde os segundos e muda uma vez por minuto, as barras de progresso do Spotify e do YouTube só andam quando chega uma leitura nova (mais ou menos a cada 10 segundos), e este painel mede a cada 5 segundos em vez de 2. |

Tudo volta quando o nível é baixado.

**Modo jogo** confere, a cada 4 segundos, se um jogo está aberto. Enquanto um estiver:

- O nível fica em pelo menos **Desempenho** (o painel avisa embaixo do controle; um nível mais alto que você escolheu continua).
- O **limite do processador** fica em no máximo **25%**, e o **limite de memória** em no máximo **1 GB**. Um limite seu mais rígido continua valendo; os controles continuam mostrando os seus valores.
- No Windows, o navegador e os processos web dele rodam com **prioridade abaixo do normal**, para o jogo usar o processador primeiro.

A linha do modo jogo mostra *Jogo detectado* com o nome do jogo enquanto isso dura. Tudo volta quando o jogo fecha ou o modo jogo é desligado. A mudança vai para o log de erros como informação, para explicar um navegador mais lento.

O que conta como jogo:

| Sistema | Detectado |
| --- | --- |
| **Windows** | O programa na frente ocupa a tela (o estado "ocupado" ou "Direct3D em tela cheia" do próprio Windows, que ele usa para segurar notificações), ou roda de uma pasta de jogos: uma biblioteca da Steam (`steamapps\common`), Epic Games, GOG, Riot Games ou Xbox (`XboxGames`). O próprio navegador, o Wallpaper Engine e os launchers nunca contam. Um player de vídeo em tela cheia também conta, porque o Windows o informa do mesmo jeito. |
| **Linux** | Um programa rodando da pasta de jogos de uma biblioteca da Steam, nativo ou pelo Proton. Um programa ocupando a tela não é detectado (o Wayland não diz a outros programas qual janela está na frente), e a prioridade não é baixada (subir de volta precisa de privilégios, então o navegador ficaria mais lento). Ainda não testado. |

## Limpeza

Escolha o que limpar e aperte **Limpar selecionados**; o botão pede um segundo clique para confirmar, porque nada disso pode ser desfeito.

| Item | O que limpa |
| --- | --- |
| **Cache** | Cópias salvas de páginas e arquivos. Os sites podem carregar um pouco mais devagar uma vez. |
| **Cookies e dados dos sites** | Cookies, armazenamento local, bancos de dados e service workers que os sites guardam. Você sai das contas dos sites em que estiver logado. |
| **Histórico de navegação** | O histórico de páginas visitadas do navegador. |
| **Lista de downloads** | Os downloads concluídos saem da lista; os arquivos continuam no disco. |

Só o cache vem marcado ao abrir o painel. O resultado aparece no painel: o que foi limpo, ou o que não deu para limpar.

### Quanto será limpo

O topo da página de limpeza mostra **quanto espaço os itens marcados ocupam** (e, portanto, quanto será limpo), e cada item mostra o seu tamanho. É medido no disco, não chutado: somam-se as pastas de cache e de dados de sites do motor, e o histórico e a lista de downloads têm o tamanho dos seus registros (os arquivos baixados não são tocados, então a lista é pequena). Os números seguem o período escolhido, contando os arquivos alterados pela última vez antes dele, e são medidos de novo quando você muda as escolhas e depois de uma limpeza. Uma pasta muito grande pode ser medida só em parte, e aí aparece "pelo menos". Onde um item não pode ser medido no período escolhido (cache e cookies por idade no Linux), aparece "—" e a página avisa.

### Limpar por idade

Em **Limpar o que tem mais de**, escolha **Tudo**, **5**, **10**, **20**, **30** ou **90 dias** para limpar só o que é mais antigo que isso e manter o mais novo. Vale para cada item marcado:

- **Histórico**: as visitas (e as abas fechadas recentemente) de antes disso.
- **Lista de downloads**: os downloads concluídos registrados antes disso. Um download concluído sem data conhecida é mantido.
- **Cache e cookies/dados dos sites**: o que o motor guardou antes disso. **Só no Windows**: no Linux o motor só consegue limpar o que mudou nos últimos dias, o oposto, então com uma idade escolhida esses dois avisam que não está disponível (escolha **Tudo** para limpá-los).

### Limpeza automática

A chave **Limpeza automática** (desligada por padrão) limpa sozinha os itens marcados, só o que é mais antigo que o período escolhido. Ela precisa de um período (5, 10, 20, 30 ou 90 dias) e de pelo menos um item: limpar tudo automaticamente (o que deslogaria você dos sites) nunca é feito, então a chave não liga com **Tudo**, e ela se desliga sozinha se você escolher **Tudo** ou desmarcar todos os itens. Enquanto está ligada, a página abre mostrando o que ela está configurada para limpar, e mudar os itens ou o período muda a limpeza automática também.

Ela roda cerca de um minuto depois de abrir o navegador e depois mais ou menos uma vez por dia, nunca com mais frequência. É silenciosa; se um item não puder ser limpo, o motivo vai para o log de erros como aviso. A escolha fica salva neste dispositivo. No Linux, cache e cookies não podem ser limpos por idade, então são registrados no log e pulados.

A página de limpeza tem o mesmo tamanho da página principal, então o painel não muda de tamanho ao ir de uma para a outra.

## Bom saber

- O cache e os dados dos sites são limpos em cada armazenamento de dados alcançável por uma página aberta. Workspaces com dados isolados têm um armazenamento próprio; o de um workspace cujas abas estão todas hibernadas só é alcançado quando uma delas acorda.
- As configurações do próprio navegador (tema, paleta de cores, botões da barra) ficam no mesmo armazenamento dos sites quando os dados são compartilhados. Elas são guardadas antes de limpar os dados dos sites e escritas de volta depois, então limpar dados dos sites não zera o navegador.
- O Windows usa o perfil do WebView2 (`ClearBrowsingData`) e o Linux usa o gerenciador de dados do WebKitGTK. O Linux ainda não foi testado.
